//! Work that the app and the command line both do on a workspace. Keeping it in one place means the
//! two cannot handle things differently, secret values above all.

pub mod changes;
pub mod export;
pub mod import;
pub mod names;
pub mod presets;
pub mod scan;
pub mod search;
pub mod secrets;
pub mod spec;
pub mod trash;
pub mod values;
pub mod workspace;

use apivo_local::DbError;
use apivo_store::StoreError;

/// Errors of the shared work. The messages are written for the user.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// The caller passed something wrong, for example a missing name.
    #[error("{0}")]
    Invalid(String),
    /// This cannot be done right now.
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
