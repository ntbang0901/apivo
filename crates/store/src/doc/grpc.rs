use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, Field, SendSettings};
use crate::compact;

/// A gRPC call as the user wrote it, with `{{variable}}` still in place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GrpcDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    /// `grpcs://`, `grpc://` or just host and port.
    #[serde(deserialize_with = "super::text")]
    pub url: String,
    /// `package.Service/Method`.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub method: String,
    /// Empty follows the folder, then the collection, then reflection.
    #[serde(skip_serializing_if = "compact::none")]
    pub definition: Option<GrpcDefinition>,
    /// The first message is that of a unary call; the rest are for streams.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub messages: Vec<GrpcMessage>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub metadata: Vec<Field>,
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub options: GrpcOptions,
    /// Only `verifyTls`, `disabledTls` and `ciphers` have an effect.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    /// Like `RequestDoc::extra`.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GrpcMessage {
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub name: String,
    /// JSON.
    #[serde(deserialize_with = "super::text")]
    pub text: String,
}

/// Where to get the protobuf definition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GrpcDefinition {
    /// Ask the server even when a parent has a file.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub reflection: bool,
    /// A `.proto` file, a folder, a `.protoset` file or an https link. Paths are relative to the
    /// workspace root.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub files: Vec<String>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub import_paths: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GrpcOptions {
    /// Empty means no limit.
    #[serde(skip_serializing_if = "compact::none")]
    pub deadline_ms: Option<u32>,
    /// Name used for SNI and certificate checks when it differs from the host in the address.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub server_name: String,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub show_defaults: bool,
    /// Largest message to receive. Empty is 64 MB, 0 is no limit.
    #[serde(skip_serializing_if = "compact::none")]
    pub max_message_mb: Option<u32>,
}

/// The gRPC part set for every request in a collection or folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupGrpc {
    #[serde(skip_serializing_if = "compact::none")]
    pub definition: Option<GrpcDefinition>,
}
