use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Chuỗi cố định máy khách dựa vào để biết làm gì tiếp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    Unauthorized,
    /// Không có, hoặc có mà không được thấy.
    NotFound,
    Forbidden,
    /// Cần nhập lại mật khẩu hay mã, xem `detail.need`.
    Confirm,
    Invalid,
    Conflict,
    Forked,
    Resync,
    TooLarge,
    TooMany,
    Busy,
    Internal,
}

impl ErrorCode {
    pub fn status(self) -> u16 {
        match self {
            Self::Unauthorized => 401,
            Self::NotFound => 404,
            Self::Forbidden | Self::Confirm => 403,
            Self::Invalid => 400,
            Self::Conflict | Self::Forked | Self::Resync => 409,
            Self::TooLarge => 413,
            Self::TooMany => 429,
            Self::Busy => 503,
            Self::Internal => 500,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ErrorInfo {
    pub code: ErrorCode,
    /// Câu tiếng Việt cho người đọc.
    pub message: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ErrorBody {
    pub error: ErrorInfo,
}
