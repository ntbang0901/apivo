use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, Field, SendSettings};
use crate::compact;

/// Một lời gọi gRPC như người dùng soạn, còn nguyên `{{biến}}`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GrpcDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    /// `grpcs://`, `grpc://` hoặc chỉ có máy và cổng.
    #[serde(deserialize_with = "super::text")]
    pub url: String,
    /// `gói.Service/Method`.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub method: String,
    /// Trống là theo folder, collection, rồi tới reflection.
    #[serde(skip_serializing_if = "compact::none")]
    pub definition: Option<GrpcDefinition>,
    /// Tin đầu là tin của lời gọi một-một; các tin sau dùng cho luồng.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub messages: Vec<GrpcMessage>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub metadata: Vec<Field>,
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub options: GrpcOptions,
    /// Chỉ `verifyTls`, `disabledTls`, `ciphers` có tác dụng.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    /// Như `RequestDoc::extra`.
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

/// Lấy định nghĩa protobuf ở đâu.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GrpcDefinition {
    /// Hỏi server dù cấp cha có file.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub reflection: bool,
    /// File `.proto`, thư mục, file `.protoset` hoặc link https. Đường dẫn tính từ gốc workspace.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub files: Vec<String>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub import_paths: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GrpcOptions {
    /// Trống là không giới hạn.
    #[serde(skip_serializing_if = "compact::none")]
    pub deadline_ms: Option<u32>,
    /// Tên dùng cho SNI và để kiểm chứng chỉ, khi khác máy ghi ở địa chỉ.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub server_name: String,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub show_defaults: bool,
    /// Cỡ tin nhận tối đa. Trống là 64 MB, 0 là không giới hạn.
    #[serde(skip_serializing_if = "compact::none")]
    pub max_message_mb: Option<u32>,
}

/// Phần gRPC đặt chung cho mọi request trong một collection hay folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupGrpc {
    #[serde(skip_serializing_if = "compact::none")]
    pub definition: Option<GrpcDefinition>,
}
