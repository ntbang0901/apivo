use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

/// One row of the check table: what to look at, how to compare, what to expect.
///
/// `check` and `is` are text rather than enums, so a row written by a newer app can still be read
/// and is kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct CheckDoc {
    /// `status`, `time`, `size`, `header`, `cookie`, `body`, `json`, `xpath`, `css`, `schema`
    /// or `example`.
    #[serde(deserialize_with = "super::text")]
    pub check: String,
    /// Header or cookie name, JSONPath, XPath, CSS selector, or example name.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub path: String,
    #[serde(
        rename = "is",
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub op: String,
    /// Expected value, accepts `{{variable}}`. A range is written `200..299`.
    #[serde(skip_serializing_if = "compact::none")]
    pub value: Option<Value>,
    /// Test name set by the user. Empty lets the app name it.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub name: String,
    #[serde(skip_serializing_if = "compact::on")]
    pub enabled: bool,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for CheckDoc {
    fn default() -> Self {
        Self {
            check: String::new(),
            path: String::new(),
            op: String::new(),
            value: None,
            name: String::new(),
            enabled: true,
            extra: Map::new(),
        }
    }
}

/// A check row has no name of its own: two rows are the same when they look at the same place the
/// same way. Returns `None` when `row` is not a check row.
pub(crate) fn same_check(row: &Map<String, Value>) -> Option<String> {
    row.contains_key("check").then(|| {
        let part = |key| row.get(key).and_then(Value::as_str).unwrap_or_default();
        [part("check"), part("path"), part("is")].join("\n")
    })
}

impl CheckDoc {
    pub fn new(check: &str, path: &str, op: &str, value: &str) -> Self {
        Self {
            check: check.into(),
            path: path.into(),
            op: op.into(),
            value: (!value.is_empty()).then(|| value.into()),
            ..Self::default()
        }
    }

    /// The expected value as text, even when the file holds a number or `true`.
    pub fn expected(&self) -> String {
        match &self.value {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => text.clone(),
            Some(value) => value.to_string(),
        }
    }
}
