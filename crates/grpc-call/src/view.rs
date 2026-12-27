//! Kết quả gRPC như giao diện và báo cáo đọc.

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
    /// Nghĩa của mã, bằng tiếng Việt.
    pub explain: String,
    /// Câu server gửi kèm mã, hoặc câu của app khi app đóng luồng.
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
    /// Số tin đầu bị bỏ khỏi body vì vượt chỗ giữ.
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
    /// App đóng vì tin vượt giới hạn hay không đọc được.
    App,
}

/// Việc app gợi ý làm ngay khi lời gọi hỏng.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind", content = "name")]
#[ts(rename = "GrpcHint")]
pub enum Hint {
    UseTls,
    UsePlain,
    /// Chọn hay sửa file định nghĩa.
    Definition,
    /// Tên có ghi trong chứng chỉ của server.
    ServerName(String),
}
