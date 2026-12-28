use s1post_git::Error as GitError;
use s1post_local::DbError;
use s1post_runner::{PlanError, RunnerError};
use s1post_store::StoreError;
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// Thứ được nhắc tới không còn nữa.
    NotFound,
    /// File đã bị sửa từ bên ngoài. `detail.id` là phần tử bị đụng.
    Conflict,
    /// Nơi gọi đưa tham số sai.
    Invalid,
    /// Việc này không làm được lúc này. `message` nói vì sao và phải làm gì.
    Refused,
    NoWorkspace,
    /// Chưa mở được phần giữ giá trị bí mật.
    Locked,
    /// Két bí mật đang chờ mật khẩu.
    VaultLocked,
    /// Kho ngoài cần người đăng nhập. `detail.store` là ID của kết nối.
    KeystoreSignIn,
    Internal,
}

/// Lỗi hiện thẳng cho người dùng.
#[derive(Clone, Debug, Serialize, TS, thiserror::Error)]
#[error("{message}")]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<Value>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Invalid, message)
    }

    pub fn refused(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Refused, message)
    }

    pub fn internal(message: impl std::fmt::Display) -> Self {
        Self::new(ErrorCode::Internal, message.to_string())
    }

    /// Một phần của app bị panic. Chỗ hỏng đã được ghi lại ngay lúc đó.
    pub(crate) fn broken() -> Self {
        Self::internal("the app hit an internal error; the details are in the app log")
    }
}

impl From<s1post_shared::Error> for ApiError {
    fn from(error: s1post_shared::Error) -> Self {
        match error {
            s1post_shared::Error::Store(error) => error.into(),
            s1post_shared::Error::Db(error) => error.into(),
            s1post_shared::Error::Json(error) => error.into(),
            s1post_shared::Error::Invalid(message) => Self::invalid(message),
            s1post_shared::Error::Refused(message) => Self::refused(message),
            s1post_shared::Error::NotFound(message) => Self::not_found(message),
            s1post_shared::Error::Internal(message) => Self::internal(message),
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        let message = error.to_string();
        match error {
            StoreError::NotFound(_) => Self::not_found(message),
            StoreError::Conflict { id } => Self {
                detail: Some(json!({ "id": id })),
                ..Self::new(ErrorCode::Conflict, message)
            },
            StoreError::Io { .. }
            | StoreError::Broken(_)
            | StoreError::Refused(_)
            | StoreError::Newer(_) => Self::refused(message),
        }
    }
}

impl From<DbError> for ApiError {
    fn from(error: DbError) -> Self {
        let code = match error {
            DbError::Unsealable | DbError::Key(_) => ErrorCode::Locked,
            DbError::Newer
            | DbError::NameTaken(_)
            | DbError::StoreNameTaken(_)
            | DbError::Linked(_) => ErrorCode::Refused,
            DbError::NoVaultItem | DbError::NoVaultStore => ErrorCode::NotFound,
            DbError::Sqlite(_) | DbError::Json(_) => ErrorCode::Internal,
        };
        Self::new(code, error.to_string())
    }
}

/// `detail.trouble` cho giao diện biết nên đưa nút làm tiếp nào.
impl From<GitError> for ApiError {
    fn from(error: GitError) -> Self {
        Self {
            detail: Some(json!({ "trouble": format!("{:?}", error.trouble()) })),
            ..Self::refused(error.to_string())
        }
    }
}

impl From<RunnerError> for ApiError {
    fn from(error: RunnerError) -> Self {
        Self::refused(error.to_string())
    }
}

impl From<PlanError> for ApiError {
    fn from(error: PlanError) -> Self {
        Self::refused(error.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self::internal(error)
    }
}

impl From<tokio::task::JoinError> for ApiError {
    fn from(_: tokio::task::JoinError) -> Self {
        Self::broken()
    }
}
