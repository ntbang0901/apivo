//! Data types shared between crates.
//!
//! This crate does no networking and knows no collection file format, so the other crates can
//! depend on it without depending on each other.

mod auth;
mod body;
mod cookie;
mod exchange;
mod headers;
mod number;
mod url;
mod variables;

/// The app name in text users read. Commands, files and links keep the name used in code. Must match
/// `app/src/brand/name.ts` and `tauri.conf.json`; a UI test enforces this.
pub const APP_NAME: &str = "apivo";

/// The command users type in a terminal, under the same rule as [`APP_NAME`].
pub const COMMAND: &str = "s1post";

/// "1 request", "2 requests", for nouns whose plural only adds an "s".
pub fn plural(count: impl std::fmt::Display, noun: &str) -> String {
    let count = count.to_string();
    let ending = if count == "1" { "" } else { "s" };
    format!("{count} {noun}{ending}")
}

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
