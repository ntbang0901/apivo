//! Mock trả lời bằng code JavaScript đặt cạnh nó.

mod files;
mod host;
mod matching;
mod plan;
mod run;
mod state;

use std::{
    collections::HashMap,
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

/// Chỗ code đang hỏng.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CodeProblem {
    pub scenario: String,
    pub message: String,
    /// `file:dòng:cột`, đường dẫn tính từ thư mục của mock.
    pub at: Option<String>,
    /// Bản chạy được trước đó vẫn đang trả lời.
    pub stale: bool,
}

impl CodeProblem {
    fn shown(&self) -> String {
        match &self.at {
            Some(at) => format!("{} ở {at}", self.message),
            None => self.message.clone(),
        }
    }
}

/// Bản đọc mock mới nhất. Môi trường đang chạy thấy ngay request, ví dụ và biến đã đổi.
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
    /// Môi trường theo tên kịch bản, mở ở lời gọi đầu tiên.
    runs: Mutex<HashMap<String, Arc<Run>>>,
    state: Arc<State>,
    recorder: Recorder,
    datasets: Option<Arc<dyn Datasets>>,
    port: u16,
    problem: Mutex<Option<CodeProblem>>,
}

/// Code của một mock đang chạy. State còn nguyên khi code được sửa.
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
            problem: Mutex::default(),
        })))
    }

    pub fn state(&self) -> Arc<State> {
        self.0.state.clone()
    }

    pub fn problem(&self) -> Option<CodeProblem> {
        lock(&self.0.problem).clone()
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

    /// Chờ môi trường mới sẵn sàng và ghi lại chỗ hỏng.
    async fn check(&self, run: &Run, has_older: bool) -> bool {
        let found = run.ready().await;
        let is_ready = found.is_ok();
        *lock(&self.0.problem) = found.err().map(|problem| CodeProblem {
            stale: has_older,
            ..problem
        });
        is_ready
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
            let message = format!("kịch bản \"{scenario}\" chưa có file {scenario}.js");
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
            tokio::spawn(async move { code.check(&watched, false).await });
        }
        run.call(id, session, call, plan.max_body).await
    }

    /// Thay bản đọc mock. Code đổi thì dựng môi trường mới, và chỉ thay môi trường cũ khi bản mới chạy được.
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
                // Lần lưu sau đã tới trước khi bản này kịp chạy thì bỏ bản này.
                let is_ready = code.check(&next, has_older).await;
                if !is_ready || code.plan().fingerprint != fingerprint {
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
