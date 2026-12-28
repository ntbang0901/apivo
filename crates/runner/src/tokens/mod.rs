//! Tokens from a provider or a login request: fetched when missing, refreshed near expiry, and never
//! fetched several times by concurrent requests.

mod authorize;
mod aws;
mod desk;
pub(crate) mod login_request;
mod moment;
mod params;
mod store;

pub(crate) use authorize::{Authorized, Caller, Lease};
pub use aws::{CliSession, KIND as AWS_V4, aws_profile_of};
pub use desk::{Desk, Want};
pub use login_request::KIND as LOGIN_REQUEST;
pub(crate) use params::{keep_login, keep_sent, keep_used, needs_person, without_paste};
pub use store::{MemoryTokens, TokenInfo, TokenOrigin, TokenStore, Tokens};

/// Starts the not-sent reason when someone must sign in. Other code recognises this case by it.
pub const LOGIN_NEEDED: &str = "sign-in required";
/// Starts the not-sent reason when getting a token failed.
pub const NO_TOKEN: &str = "could not get a token";
/// Starts the not-sent reason when there are no AWS keys.
pub const NO_KEYS: &str = "could not get AWS keys";

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("{LOGIN_NEEDED}: {0}")]
    LoginNeeded(String),
    #[error("{NO_TOKEN}: {0}")]
    Failed(String),
    #[error("{NO_KEYS}: {0}")]
    Keys(String),
}

impl TokenError {
    /// The reason without the common prefix.
    pub fn reason(&self) -> &str {
        match self {
            Self::LoginNeeded(reason) | Self::Failed(reason) | Self::Keys(reason) => reason,
        }
    }

    pub(crate) fn failed(reason: impl ToString) -> Self {
        Self::Failed(reason.to_string())
    }
}
