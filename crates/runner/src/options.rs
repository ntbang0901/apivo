use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};

use apivo_cookies::Jar;
use apivo_core::Scope;
use apivo_http::{ClientConfig, Detour, Upgrade};
use apivo_model::Settings;

use crate::{
    CookieGate,
    call::{Caller, Viewer},
    datasets::Datasets,
    files::FileAccess,
    plan::Selection,
    rows::{Beyond, Rows},
    saved::{Errand, SavedRequests},
    seal::Seal,
    tokens::{MemoryTokens, Tokens},
    vault::Vault,
};

/// Built once and used for many runs.
#[derive(Clone)]
pub struct RunnerConfig {
    /// Its `cookies` entry is replaced by `jar`.
    pub client: ClientConfig,
    pub jar: Arc<Jar>,
    pub files: FileAccess,
    pub user_agent: String,
    /// Name of the header that gets a random ID per request. `None` sends none.
    pub request_id_header: Option<String>,
    /// Variables reachable through `{{env:NAME}}`. The caller chooses them, since someone else's
    /// collection could send them away.
    pub environment: HashMap<String, String>,
    pub aws: Option<AwsSource>,
    /// Limit on the decompressed response size.
    pub max_body: Option<u64>,
    /// Limit on response headers.
    pub max_headers: Option<usize>,
    /// Memory for the scripts of one run, in bytes. A script reading a large response gets more for it.
    pub script_memory: Option<usize>,
    /// Obtained tokens. Kept only in memory by default.
    pub tokens: Arc<Tokens>,
    /// Added when someone has to sign in, since how to do it depends on where this runs.
    pub login_hint: Option<&'static str>,
}

impl RunnerConfig {
    pub fn new(files: FileAccess) -> Self {
        Self {
            client: ClientConfig::default(),
            jar: Arc::default(),
            files,
            user_agent: concat!("apivo/", env!("CARGO_PKG_VERSION")).to_owned(),
            request_id_header: None,
            environment: HashMap::new(),
            aws: None,
            max_body: None,
            max_headers: None,
            script_memory: None,
            tokens: Arc::new(Tokens::new(MemoryTokens::default())),
            login_hint: None,
        }
    }
}

/// Where to read AWS CLI profiles.
#[derive(Clone, Debug)]
pub struct AwsSource {
    /// Usually `~/.aws`.
    pub directory: PathBuf,
    /// Profile for every request with empty keys, overriding the request's. `None` follows each
    /// request.
    pub profile: Option<String>,
}

/// Settings of one run.
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    pub environment: Scope,
    pub globals: Scope,
    pub selection: Selection,
    /// Each iteration uses one row.
    pub data: Rows,
    pub beyond: Beyond,
    /// `None` follows the number of data rows, or one iteration without data.
    pub iterations: Option<u32>,
    /// Run only these, to rerun failures. Empty runs everything.
    pub picks: Vec<Pick>,
    pub parallel: Parallel,
    /// Delay before each request except the first.
    pub delay: Duration,
    pub limits: Limits,
    /// Send settings for the whole run. Settings in the collection win.
    pub settings: Settings,
    /// Ignores proxies saved in the collection, when the person running chose the route.
    pub ignore_saved_proxy: bool,
    pub stop_on_failure: bool,
    /// Stop only on send or script errors; failed tests continue.
    pub stop_on_error: bool,
    /// Do not send requests with undeclared variables.
    pub require_variables: bool,
    pub retry: Option<Retry>,
    /// Build and sign requests but send nothing, scripts included.
    pub preview: bool,
    /// Answers to `{{?One-time code}}` variables, by question name.
    pub answers: HashMap<String, String>,
    /// Where to find requests and responses outside this run. `None` knows only the running collection.
    pub saved_requests: Option<Arc<dyn SavedRequests>>,
    /// Whether this run is one another request is waiting for.
    pub errand: Errand,
    /// Source of `{{vault:name}}` and `pm.vault`. `None` means no vault.
    pub vault: Option<Arc<dyn Vault>>,
    /// Who allows scripts to read other hosts' cookies. `None` allows everything.
    pub cookie_gate: Option<Arc<dyn CookieGate>>,
    /// Where `pm.datasets` asks. `None` means no datasets.
    pub datasets: Option<Arc<dyn Datasets>>,
    /// Values for `{{name}}` that no variable has: dataset, source and view names to their IDs.
    pub names: Arc<HashMap<String, String>>,
    /// The chosen request's send asks to upgrade the protocol. Script and token requests stay plain
    /// HTTP.
    pub upgrade: Option<Upgrade>,
    /// Who watches and controls the chosen request's non-HTTP call.
    pub viewer: Option<Viewer>,
    /// Also ask the questions inside non-HTTP documents up front. Only on when the user calls the item
    /// by hand, since runs skip it.
    pub asks_calls: bool,
    /// Who can call non-HTTP items. Without one those items are skipped.
    pub callers: Vec<Arc<dyn Caller>>,
    /// Origins answered elsewhere, such as a mock started for this run.
    pub detours: Vec<Detour>,
    /// Which scripts run without seeing secrets. `None` runs every script openly.
    pub seal: Option<Arc<dyn Seal>>,
}

/// Some requests of one iteration. They still get that iteration's data row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pick {
    pub iteration: u32,
    /// As in [`Selection`].
    pub items: Vec<String>,
}

/// Running several things at once.
///
/// Each iteration then starts from the initial variables and sees no changes from other iterations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parallel {
    /// Requests run at once, also iterations run at once. 0 and 1 mean one at a time.
    pub threads: u32,
    /// Independent folders and requests. Adjacent ones in an iteration run at once.
    pub together: Vec<String>,
    /// All threads share the `Runner` cookie jar. Otherwise each gets a copy, discarded at the end.
    pub shared_cookies: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    pub total: Option<Duration>,
    pub request: Option<Duration>,
    pub script: Option<Duration>,
}

/// Reruns a failed request with its scripts, to wait for a background job to finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retry {
    /// Retries, not counting the first attempt.
    pub times: u32,
    pub wait: Duration,
    /// Treat status 400 and above as failures.
    pub on_error_status: bool,
}
