//! Data types shared between crates.
//!
//! This crate does no networking and knows no collection file format, so the other crates can
//! depend on it without depending on each other.

mod auth;
mod body;
mod brand;
mod cookie;
mod exchange;
mod headers;
mod number;
mod url;
mod variables;

/// "1 request", "2 requests", for nouns whose plural only adds an "s".
pub fn plural(count: impl std::fmt::Display, noun: &str) -> String {
    let count = count.to_string();
    let ending = if count == "1" { "" } else { "s" };
    format!("{count} {noun}{ending}")
}

pub use auth::Auth;
pub use body::{Body, Part};
pub use brand::{APP_NAME, COMMAND, OLD_NAME, env_names, env_var, is_link_scheme};
pub use cookie::{CookieStore, RefusedCookie};
pub use exchange::{
    CertInfo, ClientAuth, Connection, Exchange, Hop, HttpVersion, Request, Response, SentRequest,
    Timings, TlsInfo,
};
pub use headers::{Header, Headers, charset};
pub use number::number_to_js;
pub use url::WireUrl;
pub use variables::{Scope, Scopes, Variable, value_in_request, value_to_text};
