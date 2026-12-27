use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, CheckDoc, Field, GroupGrpc, RunConfig, Scripts, SendSettings, VariableDoc};
use crate::compact;

/// Phần của collection không nằm trong các file con.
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
    /// Trạng thái vòng đời do người dùng tự đặt, ví dụ "Đang làm".
    #[serde(skip_serializing_if = "compact::blank")]
    pub status: String,
    /// Mọi request bên trong đều gửi các header này, trừ khi request tự ghi header trùng tên.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub scripts: Scripts,
    /// Áp cho mọi request bên trong.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub checks: Vec<CheckDoc>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub variables: Vec<VariableDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    /// ID các environment nên dùng với collection này. Cái đầu tiên tự bật khi mở collection.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub environments: Vec<String>,
    /// Các cách chạy đã đặt tên, để cả đội và dòng lệnh dùng lại.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub runs: Vec<RunConfig>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub grpc: GroupGrpc,
    /// Như `RequestDoc::extra`.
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
    /// Như `CollectionDoc::checks`.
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
