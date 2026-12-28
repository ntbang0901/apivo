//! The thread holding the JavaScript environment and running the scripts given to it in turn.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    io,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use bytes::Bytes;
use rquickjs::{CatchResultExt, Context, Ctx, Function, Object, Persistent, Runtime};
use tokio::{runtime::Handle, sync::oneshot};

use crate::{
    EngineConfig, Host, HostError, MODULE_REGISTRY, Outcome, Script, ScriptError, assets,
    bodies::Bodies,
    control::{Control, Stop},
    engine::STACK_MARGIN,
    memory::{Budget, LimitedAllocator},
    native,
    run::{self, Stage, caught, engine_error},
    session::Reply,
};

/// The environment was broken before this script ran.
pub(crate) struct Unusable;

pub(crate) struct Job {
    pub script: Arc<Script>,
    pub host: Arc<dyn Host>,
    pub control: Arc<Control>,
    pub runtime: Handle,
    pub sender: Sender<Message>,
    pub finished: oneshot::Sender<Result<Outcome, Unusable>>,
}

/// Messages sent to the script thread.
pub(crate) enum Message {
    Start(Box<Job>),
    Reply(Box<Answered>),
    /// Only to wake the loop. The stop reason is in [`Control`].
    Wake,
}

pub(crate) struct Answered {
    pub script: u32,
    pub id: u32,
    pub reply: Result<Reply, HostError>,
}

#[derive(Clone)]
pub(crate) struct Worker {
    pub sender: Sender<Message>,
    pub is_retired: Arc<AtomicBool>,
}

impl Worker {
    pub(crate) fn is_retired(&self) -> bool {
        self.is_retired.load(Ordering::Relaxed)
    }

    /// The next script has to get a new environment. The one running here still finishes.
    pub(crate) fn retire(&self) {
        self.is_retired.store(true, Ordering::Relaxed);
    }

    pub(crate) fn start(
        &self,
        messages: Receiver<Message>,
        config: Arc<EngineConfig>,
        idle_limit: Duration,
    ) -> io::Result<()> {
        let is_retired = Arc::clone(&self.is_retired);
        thread::Builder::new()
            .name("s1post-script".into())
            .stack_size(config.stack_limit + STACK_MARGIN)
            .spawn(move || {
                let worker = RetireOnDrop(is_retired);
                work(&config, messages, idle_limit, &worker.0);
            })
            .map(|_| ())
    }
}

/// So that when the thread panics, the next script still gets a new environment.
struct RetireOnDrop(Arc<AtomicBool>);

impl Drop for RetireOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn work(
    config: &EngineConfig,
    messages: Receiver<Message>,
    idle_limit: Duration,
    is_retired: &AtomicBool,
) {
    let shared = Rc::new(Shared {
        memory: Rc::new(Budget::new(config.memory_limit)),
        bodies: RefCell::default(),
        running: RefCell::default(),
        idle_limit,
        scripts: Cell::new(0),
        messages,
        set_aside: RefCell::default(),
    });
    let tracker = Tracker::default();
    let opened = open(config, &shared, &tracker);
    let context = match opened {
        Ok(context) => context,
        Err(error) => {
            let error = engine_error(&error.to_string());
            if let Ok(Message::Start(job)) = shared.messages.recv() {
                run::refuse(*job, error);
            }
            return;
        }
    };
    context.with(|ctx| {
        let start = prepare(&ctx, config, &shared, &tracker);
        while let Ok(message) = shared.messages.recv() {
            let Message::Start(job) = message else {
                if is_retired.load(Ordering::Relaxed) {
                    break;
                }
                // A late answer for a finished script is needed by nobody.
                continue;
            };
            match &start {
                Ok(start) => {
                    let stage = Stage {
                        ctx: &ctx,
                        start,
                        shared: &shared,
                        is_retired,
                    };
                    stage.run(*job);
                }
                Err(error) => {
                    is_retired.store(true, Ordering::Relaxed);
                    run::refuse(*job, error.clone());
                }
            }
            if is_retired.load(Ordering::Relaxed) {
                break;
            }
        }
    });
    // JavaScript values have to be released before the runtime goes.
    tracker.borrow_mut().take();
}

/// What every script of the environment shares.
pub(crate) struct Shared {
    pub memory: Rc<Budget>,
    pub bodies: RefCell<Bodies>,
    pub idle_limit: Duration,
    /// The running scripts: the later ones were started by `runRequest` of the earlier ones and run on top.
    running: RefCell<Vec<(u32, Arc<Control>)>>,
    scripts: Cell<u32>,
    messages: Receiver<Message>,
    /// Answers for the scripts lying underneath.
    set_aside: RefCell<VecDeque<Box<Answered>>>,
}

impl Shared {
    /// When a lower script is stopped, nobody waits for the result of the one above either.
    pub(crate) fn stop(&self) -> Option<Stop> {
        let running = self.running.borrow();
        let ((_, current), below) = running.split_last()?;
        let is_abandoned = below.iter().any(|(_, control)| control.stop().is_some());
        if is_abandoned {
            Some(Stop::Cancelled)
        } else {
            current.stop()
        }
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        let running = self.running.borrow();
        running.iter().filter_map(|(_, it)| it.deadline()).min()
    }

    /// Returns the script's sequence number.
    pub(crate) fn enter(&self, control: &Arc<Control>) -> u32 {
        let script = self.scripts.get().wrapping_add(1);
        self.scripts.set(script);
        self.running
            .borrow_mut()
            .push((script, Arc::clone(control)));
        script
    }

    pub(crate) fn leave(&self) {
        let left = self.running.borrow_mut().pop();
        if let Some((script, _)) = left {
            self.set_aside.borrow_mut().retain(|it| it.script != script);
        }
    }

    pub(crate) fn keep_body(&self, body: Bytes) -> u32 {
        let mut bodies = self.bodies.borrow_mut();
        let id = bodies.keep(body);
        self.memory.make_room(bodies.size());
        id
    }

    /// Releases the space of dropped scripts and responses once there are enough of them.
    pub(crate) fn clean(&self, ctx: &Ctx, drain: impl FnOnce()) {
        let hold_too_much = self.bodies.borrow().hold_too_much();
        if !hold_too_much && !self.memory.is_worth_cleaning() {
            return;
        }
        ctx.run_gc();
        // Bodies are released in a job, so all jobs have to run before knowing how much is still held.
        drain();
        let mut bodies = self.bodies.borrow_mut();
        bodies.allow_more();
        self.memory.note_cleaned();
    }

    /// The next message for this script, waiting until `until`. `None` on timeout.
    pub(crate) fn receive(&self, script: u32, wait: Wait) -> Option<Message> {
        let mut set_aside = self.set_aside.borrow_mut();
        if let Some(at) = set_aside.iter().position(|it| it.script == script) {
            return set_aside.remove(at).map(Message::Reply);
        }
        let message = match wait {
            Wait::No => self.messages.try_recv().ok(),
            Wait::Until(until) => {
                let left = until.saturating_duration_since(Instant::now());
                self.messages.recv_timeout(left).ok()
            }
            Wait::Forever => self.messages.recv().ok(),
        };
        match message {
            Some(Message::Reply(answered)) if answered.script != script => {
                let running = self.running.borrow();
                if running.iter().any(|(id, _)| *id == answered.script) {
                    set_aside.push_back(answered);
                }
                Some(Message::Wake)
            }
            other => other,
        }
    }
}

pub(crate) enum Wait {
    No,
    Until(Instant),
    Forever,
}

type Tracker = Rc<RefCell<Option<Persistent<Function<'static>>>>>;

fn open(
    config: &EngineConfig,
    shared: &Rc<Shared>,
    tracker: &Tracker,
) -> rquickjs::Result<Context> {
    let runtime = Runtime::new_with_alloc(LimitedAllocator(Rc::clone(&shared.memory)))?;
    runtime.set_max_stack_size(config.stack_limit);
    let own = Rc::clone(shared);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        own.memory.must_stop() || own.stop().is_some()
    })));
    let target = Rc::clone(tracker);
    runtime.set_host_promise_rejection_tracker(Some(Box::new(
        move |ctx, promise, reason, is_handled| {
            let hook = target.borrow().clone();
            if let Some(hook) = hook.and_then(|hook| hook.restore(&ctx).ok()) {
                // This function only writes into a Map; it can only fail because the script is being stopped.
                let _ = hook
                    .call::<_, ()>((promise, reason, is_handled))
                    .catch(&ctx);
            }
        },
    )));
    Context::full(&runtime)
}

/// Builds the part shared by every script. Returns the function that starts a script.
fn prepare<'js>(
    ctx: &Ctx<'js>,
    config: &EngineConfig,
    shared: &Rc<Shared>,
    tracker: &Tracker,
) -> Result<Function<'js>, ScriptError> {
    let make = || -> rquickjs::Result<Function<'js>> {
        let native = native::shared(ctx, shared, &config.dynamic)?;
        let boot = assets::load(ctx, "#boot")?.ok_or(rquickjs::Error::Unknown)?;
        let module = Object::new(ctx.clone())?;
        boot.call::<_, ()>((module.clone(),))?;
        let boot: Function = module.get("exports")?;
        let hooks: Object = boot.call((native, MODULE_REGISTRY))?;
        let on_rejection: Function = hooks.get("onRejection")?;
        *tracker.borrow_mut() = Some(Persistent::save(ctx, on_rejection));
        for extension in &config.extensions {
            extension(ctx)?;
        }
        hooks.get::<_, Function>("ready")?.call::<_, ()>(())?;
        hooks.get("start")
    };
    make().catch(ctx).map_err(|error| caught(&error))
}
