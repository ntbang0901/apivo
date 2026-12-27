//! Việc app và dòng lệnh cùng làm trên một workspace. Để chung một chỗ thì hai bên không thể xử lý
//! khác nhau, nhất là với giá trị bí mật.

pub mod changes;
pub mod export;
pub mod import;
pub mod names;
pub mod presets;
pub mod scan;
pub mod search;
pub mod secrets;
pub mod trash;
pub mod values;
pub mod workspace;

use s1post_local::DbError;
use s1post_store::StoreError;

/// Lỗi của những việc dùng chung. Câu báo viết cho người dùng.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// Nơi gọi đưa sai, ví dụ thiếu tên.
    #[error("{0}")]
    Invalid(String),
    /// Việc này không làm được lúc này.
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Internal(String),
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub fn refused(message: impl Into<String>) -> Self {
        Self::Refused(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn internal(message: impl std::fmt::Display) -> Self {
        Self::Internal(message.to_string())
    }
}

impl From<tokio::task::JoinError> for Error {
    fn from(error: tokio::task::JoinError) -> Self {
        Self::internal(error)
    }
}
