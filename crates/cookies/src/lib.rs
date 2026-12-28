//! A cookie jar following RFC 6265, reading and writing `tough-cookie` files.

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
