use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

/// When to stop running further.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunStop {
    #[default]
    Never,
    /// Could not send, a script failed or a test failed.
    OnFailure,
    /// Only when it could not send or a script failed.
    OnError,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunCookies {
    /// The workspace's cookie jar, as when sending single requests.
    #[default]
    Shared,
    /// An empty jar used only for this run.
    Own,
}

/// Which response bodies are kept for viewing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunBodies {
    #[default]
    All,
    Failed,
    None,
}

/// Data rows taken from a view of a dataset in the workspace.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunRows {
    /// ID of the dataset.
    pub dataset: String,
    /// ID or name of the view; for a source it is every row of the source.
    pub view: String,
    /// Values for the `?` in the view, variables allowed.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub params: Vec<String>,
}

/// What later iterations use when there are more iterations than rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunBeyond {
    #[default]
    Last,
    Loop,
    Stop,
}

/// A base URL redirected to a mock.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunMock {
    /// The base URL as written in requests, for example `{{baseUrl}}`.
    pub url: String,
    /// ID of the mock.
    pub mock: String,
    /// Empty means the mock's default scenario.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scenario: String,
}

/// How to run a collection, a folder or a few requests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunConfig {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    /// IDs of the folders and requests to run. Empty means the whole collection.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub items: Vec<String>,
    /// IDs of the requests that were unchecked.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub skip: Vec<String>,
    /// Request IDs in run order. Empty follows the order in the tree.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub order: Vec<String>,
    /// Only run requests carrying one of these tags, or inside a folder that does.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    /// Skip requests carrying one of these tags.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub skip_tags: Vec<String>,
    /// `null` follows the active environment; an empty string uses none.
    #[serde(skip_serializing_if = "compact::none")]
    pub environment: Option<String>,
    /// `null` follows the number of rows in the data file.
    #[serde(skip_serializing_if = "compact::none")]
    pub iterations: Option<u32>,
    /// A CSV or JSON file. Inside the workspace it is a path relative to the workspace folder.
    #[serde(skip_serializing_if = "compact::blank")]
    pub data: String,
    /// Instead of `data`: one row of the view per iteration.
    #[serde(skip_serializing_if = "compact::none")]
    pub rows: Option<RunRows>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub beyond: RunBeyond,
    /// Pause between two requests.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub delay_ms: u32,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub stop: RunStop,
    /// How many times a failed request is resent.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub retry_times: u32,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub retry_wait_ms: u32,
    /// Status 400 and above also counts as failed and is resent.
    #[serde(skip_serializing_if = "compact::off")]
    pub retry_on_error_status: bool,
    /// Limit for the whole run, 0 is no limit.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub timeout_ms: u32,
    /// Number of iterations running at the same time.
    #[serde(skip_serializing_if = "one")]
    pub threads: u32,
    /// IDs of folders and requests that do not depend on each other, so they can run at the same
    /// time within an iteration.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub together: Vec<String>,
    /// Like `together`, chosen by tag.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub together_tags: Vec<String>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub cookies: RunCookies,
    /// Iterations running at the same time share one cookie jar.
    #[serde(skip_serializing_if = "compact::off")]
    pub threads_share_cookies: bool,
    /// Keep what scripts changed in variables after the run.
    #[serde(skip_serializing_if = "compact::on")]
    pub keep_variables: bool,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub bodies: RunBodies,
    /// Which base URLs a mock answers instead during the run.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mocks: Vec<RunMock>,
    /// Like `RequestDoc::extra`.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            items: vec![],
            skip: vec![],
            order: vec![],
            tags: vec![],
            skip_tags: vec![],
            environment: None,
            iterations: None,
            data: String::new(),
            rows: None,
            beyond: RunBeyond::default(),
            delay_ms: 0,
            stop: RunStop::default(),
            retry_times: 0,
            retry_wait_ms: 0,
            retry_on_error_status: false,
            timeout_ms: 0,
            threads: 1,
            together: vec![],
            together_tags: vec![],
            cookies: RunCookies::default(),
            threads_share_cookies: false,
            keep_variables: true,
            bodies: RunBodies::default(),
            mocks: vec![],
            extra: Map::new(),
        }
    }
}

fn one(threads: &u32) -> bool {
    compact::is_on() && *threads <= 1
}

impl RunConfig {
    /// Every ID of another item that this setup mentions.
    pub(crate) fn targets(&mut self) -> impl Iterator<Item = &mut String> {
        let Self {
            items,
            skip,
            order,
            together,
            environment,
            rows,
            mocks,
            ..
        } = self;
        [items, skip, order, together]
            .into_iter()
            .flatten()
            .chain(environment)
            .chain(rows.as_mut().map(|rows| &mut rows.dataset))
            .chain(mocks.iter_mut().map(|one| &mut one.mock))
    }
}

/// Whether this request is selected by tags. `tags` are its own and those of every level containing
/// it.
pub fn picked_by_tags(config: &RunConfig, tags: &[String]) -> bool {
    let has = |wanted: &[String]| wanted.iter().any(|tag| tags.contains(tag));
    (config.tags.is_empty() || has(&config.tags)) && !has(&config.skip_tags)
}
