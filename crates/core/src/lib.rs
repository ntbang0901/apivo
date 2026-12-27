//! Kiểu dữ liệu dùng chung giữa các crate.
//!
//! Crate này không gọi mạng và không biết định dạng file của Postman. Nhờ vậy các crate khác
//! chỉ phụ thuộc vào đây mà không phụ thuộc lẫn nhau.

mod auth;
mod body;
mod cookie;
mod exchange;
mod headers;
mod number;
mod url;
mod variables;

/// Tên app ở những câu người dùng đọc. Lệnh, file và link vẫn mang tên trong mã. Phải khớp
/// `app/src/brand/name.ts` và `tauri.conf.json`, có test của giao diện giữ.
pub const APP_NAME: &str = "apivo";

pub use auth::Auth;
pub use body::{Body, Part};
pub use cookie::{CookieStore, RefusedCookie};
pub use exchange::{
    CertInfo, ClientAuth, Connection, Exchange, Hop, HttpVersion, Request, Response, SentRequest,
    Timings, TlsInfo,
};
pub use headers::{Header, Headers, charset};
pub use number::number_to_js;
pub use url::WireUrl;
pub use variables::{Scope, Scopes, Variable, value_in_request, value_to_text};
