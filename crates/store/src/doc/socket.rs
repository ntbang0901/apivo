use s1post_inspect::payload::PayloadKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, Field, SendSettings};
use crate::compact;

/// A WebSocket connection as the user wrote it, with `{{variable}}` still in place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct WebSocketDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    /// Like `RequestDoc::url`.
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
    /// The message being written.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub message: SocketMessage,
    /// Named messages to send again.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub messages: Vec<SavedMessage>,
    /// `timeoutMs` is the limit for the handshake.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub connection: SocketConnection,
    /// Like `RequestDoc::extra`.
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

/// How to keep the connection. Empty entries use the app's defaults: no subprotocol, no reconnect,
/// 5 seconds between reconnects and a largest message of 64 MB.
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
