//! Kho cookie theo RFC 6265, đọc và ghi được file của `tough-cookie` mà Newman dùng.

mod accept;
mod cookie;
mod date;
mod domain;
mod file;
mod jar;
mod parse;
mod rebase;
mod writer;

pub use cookie::{Cookie, CookieError};
pub use jar::Jar;
