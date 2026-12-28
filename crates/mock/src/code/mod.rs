//! A mock that answers with the JavaScript code next to it.

mod files;
mod host;
mod matching;
mod plan;
mod run;
mod state;

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex, PoisonError, RwLock},
};

use s1post_runner::Datasets;
use s1post_script::{Engine, EngineConfig, ScriptError};
use serde::Serialize;
use ts_rs::TS;

pub use plan::{CodeEndpoint, endpoints, parse_size};
pub(crate) use plan::{CodePlan, HARD_BODY_LIMIT};
pub use state::{MAX_SESSION, Sessions, State};

use self::{
    host::lock,
    run::{Run, Start},
};
use crate::{
    answer::{Incoming, Reply, error},
    record::Recorder,
};

/// Where the code is failing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CodeProblem {
    pub scenario: String,
    pub message: String,
    /// `file:line:column`, the path relative to the mock folder.
    pub at: Option<String>,
    /// The previous working version is still answering.
    pub stale: bool,
}

impl CodeProblem {
    fn shown(&self) -> String {
        match &self.at {
            Some(at) => format!("{} at {at}", self.message),
            None => self.message.clone(),
        }
    }
}

/// The latest reading of the mock. A running environment sees changed requests, examples and variables at once.
#[derive(Clone)]
pub(crate) struct Current(Arc<RwLock<Arc<CodePlan>>>);

impl Current {
    fn get(&self) -> Arc<CodePlan> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, plan: Arc<CodePlan>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = plan;
    }
}

struct Inner {
    engine: Engine,
    current: Current,
    /// Environments by scenario name, opened on the first call.
    runs: Mutex<HashMap<String, Arc<Run>>>,
    state: Arc<State>,
    recorder: Recorder,
    datasets: Option<Arc<dyn Datasets>>,
    port: u16,
    /// Failures by scenario name.
    problems: Mutex<BTreeMap<String, CodeProblem>>,
}

/// The code of a running mock. State survives editing the code.
#[derive(Clone)]
pub(crate) struct Code(Arc<Inner>);

impl Code {
    pub fn new(
        plan: Arc<CodePlan>,
        port: u16,
        recorder: Recorder,
        datasets: Option<Arc<dyn Datasets>>,
    ) -> Result<Self, ScriptError> {
        let engine = Engine::new(EngineConfig {
            dynamic: Arc::new(s1post_dynamic::generate),
            extensions: vec![|ctx| s1post_webapi::install(ctx)],
            ..EngineConfig::default()
        })?;
        Ok(Self(Arc::new(Inner {
            engine,
            current: Current(Arc::new(RwLock::new(plan))),
            runs: Mutex::default(),
            state: Arc::default(),
            recorder,
            datasets,
            port,
            problems: Mutex::default(),
        })))
    }

    pub fn state(&self) -> Arc<State> {
        self.0.state.clone()
    }

    pub fn problem(&self) -> Option<CodeProblem> {
        lock(&self.0.problems).values().next().cloned()
    }

    pub fn plan(&self) -> Arc<CodePlan> {
        self.0.current.get()
    }

    fn start(&self, scenario: &str, code: &str) -> Arc<Run> {
        Run::start(Start {
            engine: &self.0.engine,
            current: self.0.current.clone(),
            scenario,
            code,
            port: self.0.port,
            state: self.0.state.clone(),
            recorder: self.0.recorder.clone(),
            datasets: self.0.datasets.clone(),
        })
    }

    /// Waits for the new environment to be ready and records where the scenario fails. If the code was saved
    /// again while waiting, this result is stale: drop it and return `false`.
    async fn check(&self, run: &Run, scenario: &str, fingerprint: u64, has_older: bool) -> bool {
        let found = run.ready().await;
        let mut problems = lock(&self.0.problems);
        if self.plan().fingerprint != fingerprint {
            return false;
        }
        match found {
            Ok(()) => {
                problems.remove(scenario);
                true
            }
            Err(problem) => {
                let stale = has_older;
                problems.insert(scenario.to_owned(), CodeProblem { stale, ..problem });
                false
            }
        }
    }

    pub async fn answer(
        &self,
        id: u64,
        scenario: &str,
        session: &str,
        call: Arc<Incoming>,
    ) -> Reply {
        let plan = self.plan();
        let Some(code) = plan.scripts.get(scenario) else {
            let message = format!("the scenario \"{scenario}\" has no {scenario}.js file yet");
            return error(500, "mockScriptError", &message);
        };
        let (run, is_new) = {
            let mut runs = lock(&self.0.runs);
            match runs.get(scenario).filter(|run| !run.is_ended()) {
                Some(run) => (run.clone(), false),
                None => {
                    let run = self.start(scenario, code);
                    runs.insert(scenario.to_owned(), run.clone());
                    (run, true)
                }
            }
        };
        if is_new {
            let (code, watched) = (self.clone(), run.clone());
            let (name, fingerprint) = (scenario.to_owned(), plan.fingerprint);
            tokio::spawn(async move { code.check(&watched, &name, fingerprint, false).await });
        }
        run.call(id, session, call, plan.max_body).await
    }

    /// Replaces the reading of the mock. When the code changed, builds a new environment and only replaces the old one if it runs.
    pub fn update(&self, plan: Arc<CodePlan>, scenario: &str) {
        let changed = self.plan().fingerprint != plan.fingerprint;
        self.0.current.set(plan.clone());
        if !changed {
            return;
        }
        let mut names: Vec<String> = lock(&self.0.runs).keys().cloned().collect();
        if names.is_empty() {
            names.push(scenario.to_owned());
        }
        for name in names {
            let Some(source) = plan.scripts.get(&name) else {
                lock(&self.0.problems).remove(&name);
                if let Some(old) = lock(&self.0.runs).remove(&name) {
                    old.stop();
                }
                continue;
            };
            let next = self.start(&name, source);
            let code = self.clone();
            let fingerprint = plan.fingerprint;
            let has_older = lock(&self.0.runs).contains_key(&name);
            tokio::spawn(async move {
                if !code.check(&next, &name, fingerprint, has_older).await {
                    next.stop();
                    return;
                }
                let old = lock(&code.0.runs).insert(name, next);
                if let Some(old) = old {
                    old.retire().await;
                }
            });
        }
    }

    pub fn stop(&self) {
        for (_, run) in lock(&self.0.runs).drain() {
            run.stop();
        }
    }
}
