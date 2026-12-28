//! A mock: a fake server running on this machine, answering with the saved examples of a
//! collection.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

/// Port of the first mock.
pub const MOCK_PORT: u16 = 4500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    /// ID of the collection that provides the examples.
    #[serde(skip_serializing_if = "compact::none")]
    pub collection: Option<String>,
    /// ID of the environment that provides variable values for response templates.
    #[serde(skip_serializing_if = "compact::none")]
    pub environment: Option<String>,
    pub port: u16,
    /// Send the headers that let a browser call from another page.
    #[serde(skip_serializing_if = "compact::on")]
    pub cors: bool,
    #[serde(rename = "match", skip_serializing_if = "compact::is_default")]
    pub matching: MockMatch,
    /// The base URL variable the app points at this mock.
    #[serde(skip_serializing_if = "compact::none")]
    pub address: Option<MockAddress>,
    #[serde(skip_serializing_if = "compact::is_default")]
    #[ts(optional, as = "Option<MockAnswers>")]
    pub answers: MockAnswers,
    /// A body larger than this is not preloaded into `req.body` for code, for example `5mb` or
    /// `unlimited`.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub max_body: Option<String>,
    /// Each session keeps its own state.
    #[serde(skip_serializing_if = "compact::off")]
    #[ts(optional, as = "Option<bool>")]
    pub sessions: bool,
    /// The source the code was generated from.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub from: Option<MockFrom>,
    pub scenarios: Vec<MockScenario>,
    /// The files in `lib/`. Present only when read from the mock's folder; a copy read from the
    /// YAML alone has `null`, and writing it touches no files.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub helpers: Option<Vec<MockHelper>>,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for MockDoc {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            collection: None,
            environment: None,
            port: MOCK_PORT,
            cors: true,
            matching: MockMatch::default(),
            address: None,
            answers: MockAnswers::default(),
            max_body: None,
            sessions: false,
            from: None,
            helpers: None,
            scenarios: vec![MockScenario {
                name: "default".into(),
                default: true,
                ..MockScenario::default()
            }],
            extra: Map::new(),
        }
    }
}

impl MockDoc {
    /// The scenario that runs when none is chosen.
    pub fn default_scenario(&self) -> Option<&MockScenario> {
        let marked = self.scenarios.iter().find(|scenario| scenario.default);
        marked.or(self.scenarios.first())
    }
}

/// How to pick an example beyond method and path.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockMatch {
    /// The incoming request body must equal the example's body.
    #[serde(skip_serializing_if = "compact::off")]
    pub body: bool,
    /// Headers with these names must equal the example's headers.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<String>,
    /// Accept a path segment with a small typo.
    #[serde(skip_serializing_if = "compact::off")]
    pub loose: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockAddress {
    /// ID of the environment holding the variables.
    #[serde(deserialize_with = "super::text")]
    pub environment: String,
    #[serde(deserialize_with = "super::text")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockScenario {
    /// Lowercase letters, digits, `-` and `_`, because the name travels in a header.
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::off")]
    pub default: bool,
    /// Request ID to the ID of the example always returned for that request.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub pins: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub faults: MockFaults,
    /// Content of the `<name>.js` file. `null` when not read from the folder, or the scenario has
    /// no code.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub code: Option<String>,
}

/// What the mock answers with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MockAnswers {
    #[default]
    Examples,
    Code,
}

/// A shared file in `lib/`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockHelper {
    /// File name without `.js`.
    pub name: String,
    pub code: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MockSourceKind {
    #[default]
    Collection,
    /// A file or link to an API description.
    Spec,
    /// A CSV or JSON table.
    Rows,
    /// A sample shopping cart.
    Sample,
    /// A workspace dataset, or a dataset file.
    Dataset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MockMode {
    /// One fixed answer per address.
    #[default]
    Static,
    /// Can create, update and delete, and remembers the data.
    Stateful,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockFrom {
    pub kind: MockSourceKind,
    /// Collection ID, path or link. Several data files are one path per line.
    #[serde(rename = "ref", skip_serializing_if = "compact::blank")]
    pub source: String,
    pub mode: MockMode,
    /// Hash of the files from the last generation.
    #[serde(skip_serializing_if = "compact::blank")]
    pub hash: String,
    /// Regenerate right away when the source changes and the code has not been edited by hand.
    #[serde(skip_serializing_if = "compact::off")]
    pub sync: bool,
}

/// Things done wrong on purpose to test an app.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub struct MockFaults {
    /// Milliseconds to wait before answering.
    #[serde(skip_serializing_if = "compact::none")]
    pub delay_ms: Option<u32>,
    /// When set, the delay is random between `delay_ms` and this number.
    #[serde(skip_serializing_if = "compact::none")]
    pub delay_max_ms: Option<u32>,
    /// Beyond this many calls in one minute, answer 429.
    #[serde(skip_serializing_if = "compact::none")]
    pub per_minute: Option<u32>,
    /// This many first calls to each address fail.
    #[serde(skip_serializing_if = "compact::none")]
    pub fail_first: Option<u32>,
    /// Status for failures. Without `fail_first`, every call returns it.
    #[serde(skip_serializing_if = "compact::none")]
    pub status: Option<u16>,
    /// Percentage of calls that return a random 5xx error.
    #[serde(skip_serializing_if = "compact::none")]
    pub chaos_percent: Option<u8>,
    #[serde(skip_serializing_if = "compact::none")]
    pub end: Option<FaultEnd>,
    /// Apply only to these addresses, for example `POST /orders/*`. Empty means every address.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub only: Vec<String>,
}

/// How to end the connection instead of answering fully.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum FaultEnd {
    /// Close the connection without sending anything.
    Close,
    /// Never answer.
    Hang,
    /// Send half the body, then close.
    Cut,
}
