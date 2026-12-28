use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, CheckDoc, Field, GroupGrpc, RunConfig, Scripts, SendSettings, VariableDoc};
use crate::compact;

/// The part of a collection that is not in its child files.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CollectionDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    /// Markdown.
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    /// Lifecycle state set by the user, for example "In progress".
    #[serde(skip_serializing_if = "compact::blank")]
    pub status: String,
    /// Every request inside sends these headers, unless it sets a header of the same name itself.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub scripts: Scripts,
    /// Applies to every request inside.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub checks: Vec<CheckDoc>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub variables: Vec<VariableDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    /// IDs of the environments to use with this collection. The first is turned on when the
    /// collection opens.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub environments: Vec<String>,
    /// Named run setups, reused by the team and the command line.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub runs: Vec<RunConfig>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub grpc: GroupGrpc,
    /// Like `RequestDoc::extra`.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct FolderDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub scripts: Scripts,
    /// Like `CollectionDoc::checks`.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub checks: Vec<CheckDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub grpc: GroupGrpc,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}
