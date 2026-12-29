//! An environment running the code of one scenario, and its watchdog.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use apivo_runner::Datasets;
use apivo_script::{Context, Engine, Environment, Host, Phase, Script};
use serde_json::json;
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
};

use super::{
    CodeProblem, Current, State,
    host::{Delivery, Pending, Pulse, RunHost, describe, lock},
};
use crate::{
    answer::{Incoming, Reply, error},
    log::CallKind,
    record::Recorder,
};

/// Code that does not come back for a job within this is considered to run forever.
const STUCK: Duration = Duration::from_secs(10);
/// The longest wait for an answer.
const SILENT: Duration = Duration::from_secs(120);
/// The old version gets this long to finish answering after a new one is up.
const LAST_ANSWERS: Duration = Duration::from_secs(5);
const WATCH_EVERY: Duration = Duration::from_millis(100);
const PING_EVERY: Duration = Duration::from_secs(1);

pub(super) struct Run {
    host: Arc<RunHost>,
    deliveries: mpsc::UnboundedSender<Delivery>,
    environment: Arc<Environment>,
    /// Set when the environment is no longer usable.
    ended: watch::Sender<Option<CodeProblem>>,
    ready: watch::Receiver<bool>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

/// The answer when the code itself breaks the call.
fn failed(status: u16, problem: &CodeProblem) -> Reply {
    let mut reply = error(status, "mockScriptError", &problem.message);
    if let Some(at) = &problem.at {
        let body = json!({"error": {
            "name": "mockScriptError", "message": problem.message, "at": at,
        }});
        reply.body = crate::answer::ReplyBody::Whole(body.to_string().into());
    }
    reply.why.note = Some(problem.shown());
    reply
}

pub(super) struct Start<'a> {
    pub engine: &'a Engine,
    pub current: Current,
    pub scenario: &'a str,
    pub code: &'a str,
    pub port: u16,
    pub state: Arc<State>,
    pub recorder: Recorder,
    pub datasets: Option<Arc<dyn Datasets>>,
}

impl Run {
    pub fn start(start: Start<'_>) -> Arc<Self> {
        let (deliveries, receiver) = mpsc::unbounded_channel();
        let (ready, is_ready) = watch::channel(false);
        let plan = start.current.get();
        let file = format!("{}.js", start.scenario);
        let script = Script {
            phase: Phase::Mock,
            source: start.code.to_owned(),
            name: file.clone(),
            context: Context {
                request_id: String::new(),
                request_name: plan.name.clone(),
                iteration: 0,
                iteration_count: 1,
                location: vec![],
                owner: plan.name.clone(),
                scopes: plan.scopes.clone(),
                request: json!({ "port": start.port }),
                response: None,
                cookies: vec![],
                veil: None,
            },
            timeout: None,
        };
        let now = Instant::now();
        let host = Arc::new(RunHost {
            current: start.current,
            scenario: start.scenario.to_owned(),
            state: start.state,
            recorder: start.recorder,
            datasets: start.datasets,
            cursors: Mutex::default(),
            deliveries: tokio::sync::Mutex::new(receiver),
            pending: Mutex::new(HashMap::new()),
            pulse: Mutex::new(Pulse {
                busy_since: Some(now),
                delivered: now,
            }),
            call: Mutex::new(None),
            ready,
        });
        let run = Arc::new(Self {
            host,
            deliveries,
            environment: Arc::new(start.engine.environment()),
            ended: watch::Sender::new(None),
            ready: is_ready,
            tasks: Mutex::default(),
        });
        let running = run.clone();
        let execute = tokio::spawn(async move {
            let host: Arc<dyn Host> = running.host.clone();
            let outcome = running.environment.run(script, host).await;
            let problem = match outcome.error {
                Some(error) => {
                    let at = error.stack.as_deref().and_then(first_place);
                    CodeProblem {
                        scenario: running.host.scenario.clone(),
                        message: format!("{}: {}", error.name, error.message),
                        at,
                        stale: false,
                    }
                }
                None => CodeProblem {
                    scenario: running.host.scenario.clone(),
                    message: "the code stopped, so the mock has to run it again".into(),
                    at: None,
                    stale: false,
                },
            };
            running.report(&problem);
            running.end(500, problem);
        });
        let watched = run.clone();
        let watch = tokio::spawn(async move { watched.watch(&file).await });
        lock(&run.tasks).extend([execute, watch]);
        run
    }

    fn report(&self, problem: &CodeProblem) {
        let call = None;
        self.host.recorder.row(
            CallKind::Script,
            &self.host.scenario,
            "error",
            "",
            &problem.shown(),
            call,
        );
    }

    /// Marks the environment broken and answers every call still waiting.
    fn end(&self, status: u16, problem: CodeProblem) {
        self.ended.send_if_modified(|ended| {
            let first = ended.is_none();
            if first {
                *ended = Some(problem.clone());
            }
            first
        });
        for (_, mut pending) in lock(&self.host.pending).drain() {
            if let Some(sender) = pending.sender.take() {
                let _ = sender.send(failed(status, &problem));
            }
        }
    }

    pub fn stop(&self) {
        for task in lock(&self.tasks).drain(..) {
            task.abort();
        }
        self.environment.close();
        let problem = CodeProblem {
            scenario: self.host.scenario.clone(),
            message: "the mock stopped".into(),
            at: None,
            stale: false,
        };
        self.end(503, problem);
    }

    /// Waits for pending calls, then stops.
    pub async fn retire(&self) {
        let started = Instant::now();
        while !lock(&self.host.pending).is_empty() && started.elapsed() < LAST_ANSWERS {
            tokio::time::sleep(WATCH_EVERY).await;
        }
        self.stop();
    }

    async fn watch(&self, file: &str) {
        loop {
            tokio::time::sleep(WATCH_EVERY).await;
            let pulse = *lock(&self.host.pulse);
            if pulse
                .busy_since
                .is_some_and(|since| since.elapsed() >= STUCK)
            {
                let problem = CodeProblem {
                    scenario: self.host.scenario.clone(),
                    message: format!(
                        "the code ran for more than {} seconds without stopping in {file}",
                        STUCK.as_secs()
                    ),
                    at: None,
                    stale: false,
                };
                self.report(&problem);
                self.end(503, problem);
                // Dropping the job running the code makes the engine interrupt it.
                for task in lock(&self.tasks).drain(..) {
                    task.abort();
                }
                self.environment.close();
                return;
            }
            let has_waiting = {
                let mut pending = lock(&self.host.pending);
                pending.retain(|_, one| !one.is_abandoned());
                !pending.is_empty()
            };
            if has_waiting && pulse.busy_since.is_none() && pulse.delivered.elapsed() >= PING_EVERY
            {
                let _ = self.deliveries.send(Delivery::Ping);
            }
        }
    }

    pub fn is_ended(&self) -> bool {
        self.ended.borrow().is_some()
    }

    /// Waits until the code has registered its server, or fails.
    pub async fn ready(&self) -> Result<(), CodeProblem> {
        let mut ready = self.ready.clone();
        let mut ended = self.ended.subscribe();
        let problem = tokio::select! {
            found = ready.wait_for(|ready| *ready) => {
                if found.is_ok() {
                    return Ok(());
                }
                None
            }
            found = ended.wait_for(Option::is_some) => found.ok().and_then(|one| one.clone()),
        };
        Err(problem.unwrap_or_else(|| CodeProblem {
            scenario: self.host.scenario.clone(),
            message: "the code stopped before receiving requests".into(),
            at: None,
            stale: false,
        }))
    }

    pub async fn call(
        &self,
        id: u64,
        session: &str,
        call: Arc<Incoming>,
        max_body: usize,
    ) -> Reply {
        let too_large = call.body.len() > max_body;
        let value = describe(id, session, &call, too_large);
        let body = (!call.body.is_empty()).then(|| call.body.clone());
        let (sender, reply) = oneshot::channel();
        {
            let mut pending = lock(&self.host.pending);
            pending.insert(id, Pending::new(call, sender));
            // It failed just before this point, so nobody will answer.
            if let Some(problem) = self.ended.borrow().clone() {
                pending.remove(&id);
                return failed(503, &problem);
            }
        }
        let _ = self.deliveries.send(Delivery::Call { value, body });
        match tokio::time::timeout(SILENT, reply).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(_)) => error(503, "mockScriptError", "the mock stopped before responding"),
            Err(_) => {
                lock(&self.host.pending).remove(&id);
                let message = format!(
                    "the code did not respond within {} seconds",
                    SILENT.as_secs()
                );
                error(504, "mockScriptError", &message)
            }
        }
    }
}

/// The first place in the stack trace, as `file:line:column`.
fn first_place(stack: &str) -> Option<String> {
    let frame = stack
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("at "))?;
    let place = match frame.strip_suffix(')') {
        Some(named) => named.rsplit_once('(')?.1,
        None => frame,
    };
    Some(place.to_owned())
}
