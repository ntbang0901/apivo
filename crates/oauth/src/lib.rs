//! OAuth 2.0: dựng từng request của các cách lấy token và đọc câu trả lời.
//!
//! Crate này không gửi gì cả. Người gọi gửi bằng HTTP client của engine nên proxy, chứng chỉ và cài
//! đặt TLS áp dụng cho bước lấy token y như cho request thường.

mod authorize;
mod aws;
mod config;
mod device;
mod discovery;
mod error;
mod fingerprint;
mod form;
mod jwt;
mod pkce;
mod postman;
mod random;
mod request;
mod token;

pub use authorize::{Answer, Authorization, Redirect};
pub use aws::{AwsKeys, AwsPortal, Registration};
pub use config::{ClientAuth, Config, ExtraParam, Grant, Place};
pub use device::{DeviceCode, Poll};
pub use discovery::{Provider, discovery_url};
pub use error::{OAuthError, ProviderError};
pub use fingerprint::fingerprint;
pub use jwt::Jwt;
pub use pkce::{Challenge, Pkce};
pub use postman::missing_in_postman;
pub use random::random_text;
pub use token::Token;

/// Kiểu `oauth2` trong `Auth`.
pub const KIND: &str = "oauth2";
