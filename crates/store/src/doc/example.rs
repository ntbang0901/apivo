use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{BodyDoc, Field};
use crate::compact;

/// A request and response pair saved as an example.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExampleDoc {
    pub id: String,
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::none")]
    pub request: Option<ExampleRequest>,
    pub response: ExampleResponse,
    /// Every resend is compared with this example. A request has only one baseline; with more, the
    /// first counts.
    #[serde(skip_serializing_if = "compact::off")]
    pub baseline: bool,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub rules: CompareRules,
    #[serde(skip_serializing_if = "Map::is_empty")]
    #[ts(skip)]
    pub other: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExampleRequest {
    pub method: String,
    #[serde(deserialize_with = "super::text")]
    pub url: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub path_params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub body: BodyDoc,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExampleResponse {
    /// 0 when the user has not set a status code.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub status: u16,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub reason: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub body: String,
    /// `body` is base64 because the content is not text.
    #[serde(skip_serializing_if = "compact::off")]
    pub base64: bool,
    /// Only the start of the body is kept because it is too long.
    #[serde(skip_serializing_if = "compact::off")]
    pub cut: bool,
    /// `json`, `xml`, `html`, `text`. Empty guesses from the headers.
    #[serde(skip_serializing_if = "compact::blank")]
    pub language: String,
}

/// How loosely or strictly a response is compared with an example.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CompareRules {
    /// Places not to compare: `$.items[*].id` in the body, `header:X-Plan`, or `status`.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub ignored: Vec<String>,
    /// Arrays in another order still count as equal.
    #[serde(skip_serializing_if = "compact::off")]
    pub any_order: bool,
    /// Array items are matched by this field. Empty matches by similarity.
    #[serde(skip_serializing_if = "compact::blank")]
    pub key: String,
    /// Object keys in another order also count as a difference.
    #[serde(skip_serializing_if = "compact::off")]
    pub key_order: bool,
}
