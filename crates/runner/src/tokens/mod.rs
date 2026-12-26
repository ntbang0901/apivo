//! Token lấy từ nhà cung cấp hay từ một request đăng nhập: lấy khi thiếu, làm mới khi sắp hết hạn, và
//! không để nhiều request cùng lúc lấy nhiều lần.

mod authorize;
mod desk;
pub(crate) mod login_request;
mod moment;
mod store;

pub(crate) use authorize::{Authorized, Caller, Lease};
pub use desk::{Desk, Want};
pub use login_request::{KIND as LOGIN_REQUEST, SavedRequests};
pub use store::{MemoryTokens, TokenInfo, TokenOrigin, TokenStore, Tokens};

/// Mở đầu lý do không gửi khi phải có người đăng nhập. Nơi khác nhận ra trường hợp này nhờ nó.
pub const LOGIN_NEEDED: &str = "cần đăng nhập";
/// Mở đầu lý do không gửi khi lấy token hỏng.
pub const NO_TOKEN: &str = "không lấy được token";

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("{LOGIN_NEEDED}: {0}")]
    LoginNeeded(String),
    #[error("{NO_TOKEN}: {0}")]
    Failed(String),
}

impl TokenError {
    pub(crate) fn failed(reason: impl ToString) -> Self {
        Self::Failed(reason.to_string())
    }
}
