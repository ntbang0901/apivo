use s1post_inspect::payload::PayloadKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, Field, SendSettings};
use crate::compact;

/// Một kết nối WebSocket như người dùng soạn, còn nguyên `{{biến}}`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct WebSocketDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    /// Như `RequestDoc::url`.
    #[serde(deserialize_with = "super::text")]
    pub url: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub path_params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    /// Tin đang soạn.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub message: SocketMessage,
    /// Các tin đã đặt tên để gửi lại.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub messages: Vec<SavedMessage>,
    /// `timeoutMs` là hạn cho lúc bắt tay.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub connection: SocketConnection,
    /// Như `RequestDoc::extra`.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SocketMessage {
    #[serde(rename = "type")]
    pub kind: PayloadKind,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedMessage {
    #[serde(deserialize_with = "super::text")]
    pub id: String,
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(rename = "type")]
    pub kind: PayloadKind,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub text: String,
}

/// Cách giữ kết nối. Mục nào trống thì app dùng mặc định: không có subprotocol, không nối lại, mỗi
/// lần nối lại cách nhau 5 giây và một tin lớn nhất 64 MB.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SocketConnection {
    #[serde(skip_serializing_if = "compact::no_items")]
    pub protocols: Vec<String>,
    #[serde(skip_serializing_if = "compact::none")]
    pub reconnect_attempts: Option<u32>,
    #[serde(skip_serializing_if = "compact::none")]
    pub reconnect_interval_ms: Option<u32>,
    #[serde(skip_serializing_if = "compact::none")]
    pub max_message_mb: Option<u32>,
}
