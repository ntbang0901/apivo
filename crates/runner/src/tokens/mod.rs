//! Token lấy từ nhà cung cấp hay từ một request đăng nhập: lấy khi thiếu, làm mới khi sắp hết hạn, và
//! không để nhiều request cùng lúc lấy nhiều lần.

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

/// Mở đầu lý do không gửi khi phải có người đăng nhập. Nơi khác nhận ra trường hợp này nhờ nó.
pub const LOGIN_NEEDED: &str = "cần đăng nhập";
/// Mở đầu lý do không gửi khi lấy token hỏng.
pub const NO_TOKEN: &str = "không lấy được token";
/// Mở đầu lý do không gửi khi không có khóa AWS.
pub const NO_KEYS: &str = "không lấy được khóa AWS";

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
    /// Lý do không kèm phần mở đầu chung.
    pub fn reason(&self) -> &str {
        match self {
            Self::LoginNeeded(reason) | Self::Failed(reason) | Self::Keys(reason) => reason,
        }
    }

    pub(crate) fn failed(reason: impl ToString) -> Self {
        Self::Failed(reason.to_string())
    }
}
