use std::{
    fmt,
    sync::Arc,
    time::{Duration, SystemTime},
};

use s1post_core::{Auth, Exchange, Hop, Request, Scopes, Variable, plural};
use s1post_http::{ProxyOverride, SendError};
use s1post_model::RequestDef;
use s1post_script::{LogLevel, Phase, ScriptError, TestResult, TestStatus, Visualizer};
use serde_json::Value;

use crate::{follow::Follower, plan::ItemInfo, vault::LoginSecrets};

/// Receives events: CLI, reports, UI. Called in the middle of the run, so it must be fast.
pub trait Listener: Send + Sync {
    fn on(&self, event: &Event);

    /// Like [`Listener::on`], with where the event came from. With concurrent requests their events
    /// interleave, and only `lane` tells them apart.
    fn on_lane(&self, _lane: Lane, event: &Event) {
        self.on(event);
    }

    /// Values that may be secret, reported before they can appear in an event.
    fn reveal(&self, _found: Reveal<'_>) {}

    /// Receives the response of a collection request as it arrives, to view it before it completes.
    fn follower(&self) -> Option<Arc<dyn Follower>> {
        None
    }
}

/// Where an event came from. Within one lane requests run one after another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Lane {
    pub iteration: u32,
    /// Position of a request running concurrently with others in the same iteration.
    pub beside: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
pub enum Reveal<'a> {
    Scopes(&'a Scopes),
    /// A variable a script just set.
    Variable(&'a Variable),
    /// Credentials after substitution.
    Login(&'a Auth),
    /// A value just taken from the vault.
    Secret(&'a str),
}

#[derive(Clone, Debug)]
pub enum Event {
    RunStarted {
        collection: String,
        iterations: u32,
        /// Requests per iteration, not counting `setNextRequest`.
        requests: usize,
    },
    IterationStarted {
        iteration: u32,
    },
    ItemStarted {
        item: Arc<ItemInfo>,
        iteration: u32,
        attempt: u32,
    },
    /// A script printed to the console.
    Console {
        item: Arc<ItemInfo>,
        level: LogLevel,
        values: Vec<Value>,
    },
    /// A query a script sent to a dataset.
    Query {
        item: Arc<ItemInfo>,
        query: Arc<QueryReport>,
    },
    /// A note from the engine, such as an undeclared variable.
    Warning {
        item: Option<Arc<ItemInfo>>,
        text: String,
    },
    /// Every exchange on the network, including requests sent by scripts.
    Traffic {
        item: Arc<ItemInfo>,
        source: Source,
        result: Delivery,
    },
    Test {
        item: Arc<ItemInfo>,
        phase: Phase,
        result: TestResult,
    },
    /// This attempt failed and will be retried. Its result does not count in reports.
    ItemRetried(Arc<ItemReport>),
    ItemFinished(Arc<ItemReport>),
    IterationFinished {
        iteration: u32,
    },
}

#[derive(Debug)]
pub struct QueryReport {
    pub dataset: String,
    pub source: Option<String>,
    /// As written, nothing substituted.
    pub sql: String,
    /// `None` when the query failed.
    pub rows: Option<u64>,
    pub elapsed: Duration,
    pub error: Option<String>,
}

/// One line, for places that can only print text.
impl fmt::Display for QueryReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.dataset, self.sql)?;
        match (&self.error, self.rows) {
            (Some(error), _) => write!(f, " → {error}"),
            (None, rows) => write!(f, " → {}", plural(rows.unwrap_or_default(), "row")),
        }
    }
}

pub type Delivery = Result<Arc<Exchange>, Arc<SendError>>;

/// Every exchange, even when the final result is an error.
pub fn hops(result: &Delivery) -> Vec<&Hop> {
    match result {
        Ok(exchange) => exchange.hops().collect(),
        Err(error) => error.hops.iter().collect(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The collection request itself.
    Request,
    /// The probe Digest and NTLM need before they can authenticate.
    Login,
    /// `pm.sendRequest`.
    Script,
    /// A saved request a script calls with `pm.execution.runRequest`.
    Nested,
    /// Getting or refreshing a token before the request.
    Token,
}

/// Everything that happened to one request in one iteration.
#[derive(Clone, Debug)]
pub struct ItemReport {
    pub item: Arc<ItemInfo>,
    /// Position in the run's request list, from 0.
    pub position: usize,
    pub iteration: u32,
    /// From 1.
    pub attempt: u32,
    pub started_at: SystemTime,
    pub elapsed: Duration,
    /// The substituted request as v2.1 JSON, with the headers that were sent.
    pub request: Value,
    pub outcome: ItemOutcome,
    pub tests: Vec<TestReport>,
    pub scripts: ScriptCount,
    pub script_errors: Vec<ScriptFailure>,
    /// `pm.sendRequest` calls completed, failed ones included.
    pub script_requests: u32,
    pub send_failures: Vec<SendFailure>,
    pub visualizer: Option<Visualizer>,
    pub warnings: Vec<String>,
}

/// Scripts executed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptCount {
    pub before_request: u32,
    pub test: u32,
}

#[derive(Clone, Debug)]
pub enum ItemOutcome {
    /// A script called `pm.execution.skipRequest()`.
    Skipped,
    /// The request is still invalid and was not sent, with the reason.
    NotSent(String),
    Failed(Arc<SendError>),
    Answered(Arc<Exchange>),
    /// A non-HTTP call that reached the server.
    Called(Arc<crate::call::Answer>),
    /// Preview mode: the request that would be sent, substituted and not signed.
    Preview {
        request: Box<Request>,
        unsigned: Box<RequestDef>,
        login: LoginSecrets,
        /// The proxy chosen for it, so a token request takes the same route.
        proxy: Option<ProxyOverride>,
    },
}

#[derive(Clone, Debug)]
pub struct TestReport {
    pub phase: Phase,
    /// Name of the collection, folder or request holding the script.
    pub owner: String,
    pub result: TestResult,
}

#[derive(Clone, Debug)]
pub struct ScriptFailure {
    pub phase: Phase,
    pub owner: String,
    pub error: ScriptError,
}

/// A `pm.sendRequest` that got no answer.
#[derive(Clone, Debug)]
pub struct SendFailure {
    pub phase: Phase,
    /// Method and URL.
    pub request: String,
    /// A Node-style code such as `ECONNREFUSED`.
    pub code: Option<&'static str>,
    pub reason: String,
}

impl ItemReport {
    /// A failed test, a script error, or could not send, script requests included. 4xx and 5xx are not failures.
    pub fn failed(&self) -> bool {
        self.has_error() || self.failed_tests().next().is_some() || !self.send_failures.is_empty()
    }

    /// Could not send, or a script error. A failed `pm.sendRequest` does not count, since it does not
    /// stop the run early.
    pub(crate) fn has_error(&self) -> bool {
        self.error().is_some() || !self.script_errors.is_empty()
    }

    /// Why the request got no answer.
    pub fn error(&self) -> Option<String> {
        match &self.outcome {
            ItemOutcome::NotSent(reason) => Some(reason.clone()),
            ItemOutcome::Failed(error) => Some(error.to_string()),
            ItemOutcome::Skipped
            | ItemOutcome::Answered(_)
            | ItemOutcome::Called(_)
            | ItemOutcome::Preview { .. } => None,
        }
    }

    pub fn exchange(&self) -> Option<&Arc<Exchange>> {
        match &self.outcome {
            ItemOutcome::Answered(exchange) => Some(exchange),
            _ => None,
        }
    }

    pub fn failed_tests(&self) -> impl Iterator<Item = &TestReport> {
        self.tests
            .iter()
            .filter(|test| matches!(test.result.status, TestStatus::Failed(_)))
    }
}
