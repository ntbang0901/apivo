use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use apivo_core::{Scope, Scopes};
use apivo_http::{Client, ClientConfig, HttpError};
use apivo_model::{Collection, PROXY_KEY};
use apivo_script::{Engine, EngineConfig, NextRequest, ScriptError};
use tokio::{sync::Semaphore, task::yield_now, time::sleep};

use crate::{
    event::{Event, ItemReport, Listener, Reveal},
    item::{Finished, Replay, Retested, Turn},
    lanes,
    logins::Logins,
    options::{Retry, RunOptions, RunnerConfig},
    plan::{self, ItemInfo, Plan, PlanError},
    reminders::Reminders,
    rows::{Beyond, Rows},
    saved::Errand,
    session::{Opened, Session, Tools},
    tokens::Desk,
};

/// Runs collections. Build once and reuse to keep connections and cookies between runs.
#[derive(Clone)]
pub struct Runner {
    tools: Arc<Tools>,
}

#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error("could not start the script engine: {0}")]
    Script(#[from] ScriptError),
}

#[derive(Clone, Debug)]
pub struct RunOutcome {
    pub end: RunEnd,
    /// Variables at the end, so the caller decides whether to save them. After a timeout these are the ones
    /// before the unfinished request; newer ones are in the last [`Reveal::Scopes`].
    pub scopes: Scopes,
    pub elapsed: Duration,
    /// Why the run was abandoned, when an iteration's data row could not be read.
    pub broken: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEnd {
    Completed,
    /// Stopped at the first failure because it was asked to.
    StoppedOnFailure,
    TimedOut,
}

impl Runner {
    pub fn new(mut config: RunnerConfig) -> Result<Self, RunnerError> {
        let client = Client::new(ClientConfig {
            cookies: Some(config.jar.clone()),
            ..std::mem::take(&mut config.client)
        })?;
        let usual = EngineConfig::default();
        let engine = Engine::new(EngineConfig {
            memory_limit: config.script_memory.unwrap_or(usual.memory_limit),
            dynamic: Arc::new(apivo_dynamic::generate),
            extensions: vec![|ctx| apivo_webapi::install(ctx)],
            ..usual
        })?;
        Ok(Self {
            tools: Arc::new(Tools::new(config, client, engine)),
        })
    }

    /// Gets tokens with the send settings of request `id` in `collection`. `None` without that request.
    pub fn desk(
        &self,
        collection: &Collection,
        id: &str,
        options: &RunOptions,
        listener: Arc<dyn Listener>,
    ) -> Option<Desk> {
        let steps = Plan::new(collection).steps;
        let step = steps.into_iter().find(|step| step.info.id == id)?;
        let settings =
            self.tools
                .request_settings(&step.settings, &options.settings, options.limits);
        Some(Desk::new(
            &self.tools,
            settings.send,
            listener,
            step.info,
            Arc::default(),
            vec![],
        ))
    }

    /// Runs the post-response scripts of one request again with the answer already received. The request
    /// is not resent, but `pm.sendRequest` in scripts is.
    pub async fn test_again(
        &self,
        collection: &Collection,
        options: RunOptions,
        replay: Replay,
        listener: Arc<dyn Listener>,
    ) -> Result<Retested, PlanError> {
        let plan = Plan::new(collection);
        let (order, _) = plan::select(&plan, &options.selection)?;
        let step = *order.first().ok_or(PlanError::Empty)?;
        let session = self.session(plan, &options, listener);
        let step = &session.steps[step];
        let turn = Turn::alone(step, options.errand.clone());
        Ok(session
            .test_again(step, turn, start(collection, options), replay)
            .await)
    }

    pub(crate) fn session(
        &self,
        plan: Plan,
        options: &RunOptions,
        listener: Arc<dyn Listener>,
    ) -> Opened {
        let mut steps = plan.steps;
        if options.ignore_saved_proxy {
            steps.iter_mut().for_each(|step| {
                step.settings.0.shift_remove(PROXY_KEY);
            });
        }
        let session = Session {
            tools: self.tools.clone(),
            scripts: self
                .tools
                .engine
                .environment_on(options.errand.clock.as_ref()),
            steps: Arc::new(steps),
            limits: options.limits,
            settings: options.settings.clone(),
            require_variables: options.require_variables,
            stop_on_failure: options.stop_on_failure,
            stop_on_error: options.stop_on_error,
            preview: options.preview,
            vault: options.vault.clone(),
            seal: options.seal.clone(),
            cookie_gate: options.cookie_gate.clone(),
            datasets: options.datasets.clone(),
            names: options.names.clone(),
            upgrade: options.upgrade.clone(),
            viewer: options.viewer.clone(),
            callers: options.callers.clone(),
            released: Arc::default(),
            listener,
            reminders: Arc::new(Reminders::default()),
            logins: Arc::new(Logins::default()),
            iteration: AtomicU32::new(0),
            beside: None,
            warnings: Mutex::default(),
            saved_requests: options.saved_requests.clone(),
            detours: options.detours.clone(),
            questions: Arc::new(options.answers.clone()),
            answers: Arc::default(),
            fetched: Arc::default(),
        };
        session.open()
    }

    /// Runs to the end, to the first failure or until the time limit. Dropping the future stops at once.
    pub async fn run(
        &self,
        collection: &Collection,
        mut options: RunOptions,
        listener: Arc<dyn Listener>,
    ) -> Result<RunOutcome, PlanError> {
        let plan = Plan::new(collection);
        let (order, notes) = plan::select(&plan, &options.selection)?;
        let iterations = options.data.laps(options.iterations, options.beyond);
        let threads = options.parallel.threads.max(1) as usize;
        let mut together = plan::chosen(&plan, &options.parallel.together);
        if threads == 1 {
            together.clear();
        }
        let laps = match &options.picks[..] {
            [] => Laps::All(iterations),
            picks => Laps::Some(
                picks
                    .iter()
                    .map(|pick| (pick.iteration, plan::chosen(&plan, &pick.items)))
                    .collect(),
            ),
        };
        let session = self.session(plan, &options, listener);
        session.emit(Event::RunStarted {
            collection: collection.name.clone(),
            iterations,
            requests: order.len(),
        });
        for text in notes {
            session.emit(Event::Warning { item: None, text });
        }
        let limit = options.limits.total;
        let course = Arc::new(Course {
            order,
            iterations,
            laps,
            data: std::mem::take(&mut options.data),
            beyond: options.beyond,
            broken: OnceLock::new(),
            delay: options.delay,
            retry: options.retry,
            threads,
            together,
            shared_cookies: options.parallel.shared_cookies,
            permits: Semaphore::new(threads),
            stopped: AtomicBool::new(false),
            errand: std::mem::take(&mut options.errand),
        });
        let start = start(collection, options);
        let clock = Instant::now();
        let session_course = course.clone();
        let (end, scopes) = if threads > 1 && course.laps.len() > 1 {
            let last = lanes::Last::new(start.clone());
            let drive = Box::pin(lanes::drive(&session, &course, &start, &last));
            let end = within(limit, drive).await;
            (end, last.scopes())
        } else {
            let mut run = Run::new(session, course, start);
            let end = within(limit, Box::pin(run.drive())).await;
            (end, run.scopes)
        };
        Ok(RunOutcome {
            end,
            scopes,
            elapsed: clock.elapsed(),
            broken: session_course.broken.get().cloned(),
        })
    }
}

/// The variables present before the first request.
pub(crate) fn start(collection: &Collection, options: RunOptions) -> Scopes {
    Scopes {
        environment: options.environment,
        globals: options.globals,
        collection: Scope {
            values: collection.variables.clone(),
            ..Scope::default()
        },
        ..Scopes::default()
    }
}

async fn within(limit: Option<Duration>, run: impl Future<Output = RunEnd>) -> RunEnd {
    match limit {
        Some(limit) => tokio::time::timeout(limit, run)
            .await
            .unwrap_or(RunEnd::TimedOut),
        None => run.await,
    }
}

/// The iterations that will run. There may be billions, so they are not listed when all are alike.
pub(crate) enum Laps {
    All(u32),
    /// Each iteration runs only the requests in its list.
    Some(Vec<(u32, HashSet<usize>)>),
}

impl Laps {
    pub fn len(&self) -> usize {
        match self {
            Self::All(count) => *count as usize,
            Self::Some(laps) => laps.len(),
        }
    }

    /// The iteration number, with the requests to run when not all.
    pub fn at(&self, place: usize) -> (u32, Option<&HashSet<usize>>) {
        match self {
            Self::All(_) => (place as u32, None),
            Self::Some(laps) => (laps[place].0, Some(&laps[place].1)),
        }
    }
}

/// What was decided up front and does not change during the run.
pub(crate) struct Course {
    /// Positions of the requests to run in each iteration.
    order: Vec<usize>,
    pub iterations: u32,
    pub laps: Laps,
    data: Rows,
    beyond: Beyond,
    broken: OnceLock<String>,
    delay: Duration,
    pub retry: Option<Retry>,
    pub threads: usize,
    together: HashSet<usize>,
    pub shared_cookies: bool,
    /// Iterations and concurrent groups share these threads.
    pub permits: Semaphore,
    /// Something failed in a run asked to stop, so other threads stop too.
    pub stopped: AtomicBool,
    errand: Errand,
}

pub(crate) struct Run {
    pub session: Opened,
    pub course: Arc<Course>,
    /// Requests of the running iteration.
    order: Vec<usize>,
    started: bool,
    pub scopes: Scopes,
}

/// Where to go after a request.
enum Next {
    To(usize),
    EndIteration,
    EndRun,
}

impl Run {
    pub fn new(session: Opened, course: Arc<Course>, scopes: Scopes) -> Self {
        Self {
            session,
            course,
            order: vec![],
            started: false,
            scopes,
        }
    }

    async fn drive(&mut self) -> RunEnd {
        for at in 0..self.course.laps.len() {
            self.lap(at).await;
            if self.course.stopped.load(Ordering::Relaxed) {
                return RunEnd::StoppedOnFailure;
            }
        }
        RunEnd::Completed
    }

    /// Runs one whole iteration.
    pub async fn lap(&mut self, at: usize) {
        let (iteration, only) = self.course.laps.at(at);
        self.order.clone_from(&self.course.order);
        if let Some(only) = only {
            self.order.retain(|step| only.contains(step));
        }
        match self.course.data.at(iteration, self.course.beyond) {
            Ok(row) => self.scopes.data = row,
            Err(problem) => {
                let _ = self.course.broken.set(problem);
                self.course.stopped.store(true, Ordering::Relaxed);
                return;
            }
        }
        self.session.iteration.store(iteration, Ordering::Relaxed);
        self.session.emit(Event::IterationStarted { iteration });
        self.session.listener.reveal(Reveal::Scopes(&self.scopes));
        let mut at = 0;
        while at < self.order.len() && !self.course.stopped.load(Ordering::Relaxed) {
            let beside = self.beside(at);
            let next = if beside > 1 {
                self.step_together(at, beside, iteration).await
            } else {
                self.step(at, iteration).await
            };
            match next {
                Next::To(next) => at = next,
                Next::EndIteration => break,
                Next::EndRun => self.course.stopped.store(true, Ordering::Relaxed),
            }
        }
        self.session.emit(Event::IterationFinished { iteration });
    }

    /// How many adjacent requests from here run at once.
    fn beside(&self, at: usize) -> usize {
        let free = |step: &&usize| self.course.together.contains(step);
        self.order[at..].iter().take_while(free).count()
    }

    async fn step_together(&mut self, at: usize, count: usize, iteration: u32) -> Next {
        self.rest().await;
        let places = at..at + count;
        let Some(scopes) = lanes::together(self, places, iteration).await else {
            return Next::EndRun;
        };
        self.scopes = scopes;
        Next::To(at + count)
    }

    async fn rest(&mut self) {
        if std::mem::replace(&mut self.started, true) {
            pause(self.course.delay).await;
        }
    }

    async fn step(&mut self, at: usize, iteration: u32) -> Next {
        self.rest().await;
        // A timeout may hit midway and the caller still needs the variables before this request, so hand out a copy.
        let scopes = self.scopes.clone();
        let place = self.place(at, iteration);
        let Finished {
            mut report,
            next,
            scopes,
        } = attempt_until_good(&self.session, &self.course, place, scopes, |kept| {
            self.scopes.clone_from(kept);
        })
        .await;
        self.scopes = scopes;
        let step = if self.session.should_stop(&report) {
            Next::EndRun
        } else {
            self.follow(next, at, &report.item)
        };
        report.warnings = self.session.take_warnings();
        self.session.emit(Event::ItemFinished(Arc::new(report)));
        step
    }

    fn follow(&self, next: Option<NextRequest>, at: usize, item: &Arc<ItemInfo>) -> Next {
        let name = match next {
            None => return Next::To(at + 1),
            Some(NextRequest::Stop) => return Next::EndIteration,
            Some(NextRequest::Go(name)) if name.is_empty() => return Next::EndIteration,
            Some(NextRequest::Go(name)) => name,
        };
        let steps = &self.session.steps;
        let Some(next) = plan::find_next(steps, &self.order, &name) else {
            self.session.warn(item, format!(
                "setNextRequest points at \"{name}\" but this run has no such request, so the iteration stops here"
            ));
            return Next::EndIteration;
        };
        let count = plan::count_named(steps, &self.order, &name);
        if count > 1 {
            let text = format!(
                "{count} requests are named \"{name}\", and setNextRequest picks the last one. Use the ID to pick another"
            );
            if self.session.reminders.is_new(&text) {
                self.session.warn(item, text);
            }
        }
        Next::To(next)
    }

    /// The request at this position of the running iteration.
    pub fn place(&self, position: usize, iteration: u32) -> Place {
        Place {
            step: self.order[position],
            position,
            iteration,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Place {
    step: usize,
    pub position: usize,
    iteration: u32,
}

/// Runs a request, retrying per `retry`. `kept` receives the variables after each attempt.
pub(crate) async fn attempt_until_good(
    session: &Arc<Session>,
    course: &Course,
    place: Place,
    mut scopes: Scopes,
    mut kept: impl FnMut(&Scopes),
) -> Finished {
    let mut attempt = 1;
    let step = &session.steps[place.step];
    loop {
        let turn = Turn {
            position: place.position,
            iteration: place.iteration,
            iteration_count: course.iterations,
            attempt,
            depth: 0,
            errand: course.errand.clone().with(&step.info.id),
            sealed: false,
        };
        session.emit(Event::ItemStarted {
            item: step.info.clone(),
            iteration: place.iteration,
            attempt,
        });
        let permit = course.permits.acquire().await;
        let finished = Box::pin(session.perform(step, turn, scopes)).await;
        drop(permit);
        match course.retry {
            Some(retry) if attempt <= retry.times && needs_retry(&finished.report, retry) => {
                scopes = finished.scopes;
                kept(&scopes);
                session.emit(Event::ItemRetried(Arc::new(finished.report)));
                pause(retry.wait).await;
                attempt += 1;
            }
            _ => return finished,
        }
    }
}

/// `sleep(0)` still waits for the next timer tick, about 1 ms per request. Yields once so a run that sends
/// nothing can still be stopped midway.
async fn pause(time: Duration) {
    if time.is_zero() {
        yield_now().await;
    } else {
        sleep(time).await;
    }
}

fn needs_retry(report: &ItemReport, retry: Retry) -> bool {
    let bad_status = report
        .exchange()
        .is_some_and(|exchange| exchange.response().status >= 400);
    report.failed() || (retry.on_error_status && bad_status)
}
