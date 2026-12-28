use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Fixed strings a client relies on to decide what to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    Unauthorized,
    /// Does not exist, or exists but may not be seen.
    NotFound,
    Forbidden,
    /// The password or code has to be entered again, see `detail.need`.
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
    /// A message for a person to read.
    pub message: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ErrorBody {
    pub error: ErrorInfo,
}
