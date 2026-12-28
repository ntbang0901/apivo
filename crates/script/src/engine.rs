use std::{
    fmt, io,
    pin::pin,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use tokio::{runtime::Handle, sync::oneshot};

use crate::{
    EngineConfig, Host, Outcome, Script, ScriptError,
    control::{Control, Rest},
    run,
    worker::{Job, Message, Unusable, Worker},
};

/// From this size on, some operating systems cannot provide a thread stack.
const MAX_STACK: usize = 15 * 1024 * 1024;
/// Stack for the Rust and C code that QuickJS does not count against its limit.
pub(crate) const STACK_MARGIN: usize = 1024 * 1024;
/// The `pm` framework alone needs a few MiB.
const MIN_MEMORY: usize = 8 * 1024 * 1024;
const MIN_STACK: usize = 128 * 1024;

/// Used when a script has no time limit: long enough to poll a service repeatedly, without hanging forever.
const IDLE_LIMIT: Duration = Duration::from_secs(60);

/// Extra wait after the time limit for the script thread to gather results. Beyond this it is stuck in a C function
/// that QuickJS cannot interrupt, such as a search in a very large array.
const GRACE: Duration = Duration::from_secs(3);

/// Settings for running scripts. Each collection run opens an [`Environment`] from here.
pub struct Engine {
    config: Arc<EngineConfig>,
    idle_limit: Duration,
}

impl Engine {
    pub fn new(mut config: EngineConfig) -> Result<Self, ScriptError> {
        if config.memory_limit < MIN_MEMORY || config.stack_limit < MIN_STACK {
            return Err(ScriptError {
                name: "RangeError".into(),
                message: format!(
                    "the engine needs at least {MIN_MEMORY} bytes of memory and {MIN_STACK} bytes of stack"
                ),
                stack: None,
            });
        }
        config.stack_limit = config.stack_limit.min(MAX_STACK - STACK_MARGIN);
        Ok(Self {
            config: Arc::new(config),
            idle_limit: IDLE_LIMIT,
        })
    }

    /// Changes how long to wait before stopping a script left with only endless timers, such as a forgotten `setInterval`.
    /// Only applies to scripts without a [`Script::timeout`].
    #[must_use]
    pub fn with_idle_limit(mut self, limit: Duration) -> Self {
        self.idle_limit = limit;
        self
    }

    /// The environment for one run: later scripts see what earlier ones left. With a `clock`, time spent
    /// waiting for the user here does not count against the script of the environment that handed it out.
    pub fn environment_on(&self, clock: Option<&Clock>) -> Environment {
        let mut environment = self.environment();
        if let Some(clock) = clock {
            environment.rest = Arc::clone(&clock.0);
        }
        environment
    }

    /// The environment of one run: later scripts see what earlier ones left.
    pub fn environment(&self) -> Environment {
        Environment {
            config: Arc::clone(&self.config),
            idle_limit: self.idle_limit,
            worker: Mutex::default(),
            rest: Arc::default(),
            is_closed: AtomicBool::new(false),
        }
    }

    /// Runs one script in its own environment. See [`Environment::run`].
    pub async fn run(&self, script: Script, host: Arc<dyn Host>) -> Outcome {
        self.environment().run(script, host).await
    }
}

/// The JavaScript environment shared by the scripts of one run: undeclared variables, functions added to prototypes and
/// library state are still there in later scripts.
///
/// When a script is stopped for time, getting stuck or running out of memory, the next one gets a new environment.
pub struct Environment {
    config: Arc<EngineConfig>,
    idle_limit: Duration,
    worker: Mutex<Option<Worker>>,
    rest: Arc<Rest>,
    is_closed: AtomicBool,
}

/// The clock limiting an environment, so that another place asking the user for it can stop it.
#[derive(Clone)]
pub struct Clock(Arc<Rest>);

impl Clock {
    pub fn hold(&self) -> Hold {
        self.0.begin();
        Hold(Arc::clone(&self.0))
    }
}

impl fmt::Debug for Clock {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Clock")
    }
}

/// While held, the time limit of every script in the environment stands still. See [`Environment::hold`].
pub struct Hold(Arc<Rest>);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.end();
    }
}

impl Environment {
    /// Runs one script until the code, timers and everything pending are done.
    ///
    /// Script errors are in [`Outcome::error`] and do not break the engine. Dropping the future stops the script. When a
    /// script calls `pm.execution.runRequest`, the other request's scripts can run here while it waits.
    pub async fn run(&self, script: Script, host: Arc<dyn Host>) -> Outcome {
        let script = Arc::new(script);
        // An earlier script may have left the environment unusable. The second attempt is always a new one.
        for _ in 0..2 {
            if let Ok(outcome) = self.attempt(&script, &host).await {
                return outcome;
            }
        }
        let error = run::engine_error("could not set up the script environment");
        run::broken(&script, Instant::now(), error)
    }

    /// The script is waiting for the user to answer, so that time does not count as the script running long.
    pub fn hold(&self) -> Hold {
        self.clock().hold()
    }

    pub fn clock(&self) -> Clock {
        Clock(Arc::clone(&self.rest))
    }

    /// Releases the thread and memory of the environment. After this every script reports an error.
    ///
    /// Functions left in the environment hold the [`Host`] and the sender to its thread, so the thread cannot tell
    /// that it is done. A host that keeps the environment has to call this, because `Drop` is never reached.
    pub fn close(&self) {
        let mut current = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
        self.is_closed.store(true, Ordering::Relaxed);
        if let Some(worker) = current.take() {
            worker.retire();
            let _ = worker.sender.send(Message::Wake);
        }
    }

    /// `Err` when the existing environment was already broken, so the script did not run.
    async fn attempt(
        &self,
        script: &Arc<Script>,
        host: &Arc<dyn Host>,
    ) -> Result<Outcome, Unusable> {
        let started = Instant::now();
        let worker = match self.worker() {
            Ok(worker) => worker,
            Err(error) => {
                let text = format!("could not create the script thread: {error}");
                return Ok(run::broken(script, started, run::engine_error(&text)));
            }
        };
        let control = Arc::new(Control::new(Arc::clone(&self.rest)));
        let _guard = StopOnDrop {
            control: Arc::clone(&control),
            sender: worker.sender.clone(),
        };
        let longest = script.timeout.map(|limit| limit.saturating_add(GRACE));
        let (finished, outcome) = oneshot::channel();
        let job = Job {
            script: Arc::clone(script),
            host: Arc::clone(host),
            control: Arc::clone(&control),
            runtime: Handle::current(),
            sender: worker.sender.clone(),
            finished,
        };
        // When the thread is gone `finished` is gone too, and the error shows below.
        let _ = worker.sender.send(Message::Start(Box::new(job)));
        let problem = match within(longest, &self.rest, outcome).await {
            Some(Ok(result)) => return result,
            Some(Err(_)) => run::engine_error("the script thread failed"),
            None => run::timeout_error(
                script,
                ". It is stuck in a built-in function that cannot be interrupted",
            ),
        };
        worker.retire();
        Ok(Outcome {
            tests: control.take_tests(),
            ..run::broken(script, started, problem)
        })
    }

    fn worker(&self) -> io::Result<Worker> {
        let mut current = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_closed.load(Ordering::Relaxed) {
            return Err(io::Error::other("the run has ended"));
        }
        if let Some(worker) = current.as_ref().filter(|worker| !worker.is_retired()) {
            return Ok(worker.clone());
        }
        let (sender, messages) = mpsc::channel();
        let worker = Worker {
            sender,
            is_retired: Arc::new(AtomicBool::new(false)),
        };
        worker.start(messages, Arc::clone(&self.config), self.idle_limit)?;
        *current = Some(worker.clone());
        Ok(worker)
    }
}

impl Drop for Environment {
    fn drop(&mut self) {
        self.close();
    }
}

/// `None` on timeout.
async fn within<T>(
    limit: Option<Duration>,
    rest: &Rest,
    work: impl Future<Output = T>,
) -> Option<T> {
    let Some(limit) = limit else {
        return Some(work.await);
    };
    let mut work = pin!(work);
    let (started, rested) = (Instant::now(), rest.total());
    loop {
        let left = limit
            .saturating_add(rest.total().saturating_sub(rested))
            .saturating_sub(started.elapsed());
        if left.is_zero() {
            return None;
        }
        if let Ok(result) = tokio::time::timeout(left, work.as_mut()).await {
            return Some(result);
        }
    }
}

struct StopOnDrop {
    control: Arc<Control>,
    sender: mpsc::Sender<Message>,
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.control.cancel();
        // Wake the loop if it is waiting. With the thread finished nobody receives this.
        let _ = self.sender.send(Message::Wake);
    }
}
