//! The gRPC result as the interface and reports read it.

use s1post_grpc::MethodKind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(rename = "GrpcResult", optional_fields)]
pub struct Outcome {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<MethodKind>,
    pub code: u32,
    pub name: String,
    /// The meaning of the code, in English.
    pub explain: String,
    /// The message the server sent with the code, or the app's message when the app closed the stream.
    pub message: String,
    pub details: Vec<Detail>,
    pub metadata: Vec<(String, String)>,
    pub trailers: Vec<(String, String)>,
    pub sent: u32,
    pub received: u32,
    #[ts(type = "number")]
    pub sent_bytes: u64,
    #[ts(type = "number")]
    pub received_bytes: u64,
    /// Number of first messages dropped from the body because they did not fit.
    pub dropped: u32,
    pub closed_by: ClosedBy,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<Hint>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "GrpcDetail")]
pub struct Detail {
    pub kind: String,
    pub json: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcClosedBy")]
pub enum ClosedBy {
    #[default]
    Server,
    You,
    Deadline,
    Network,
    /// The app closed because a message was over the limit or unreadable.
    App,
}

/// What the app suggests doing right away when a call fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind", content = "name")]
#[ts(rename = "GrpcHint")]
pub enum Hint {
    UseTls,
    UsePlain,
    /// Choose or fix the definition files.
    Definition,
    /// A name listed in the server's certificate.
    ServerName(String),
}
