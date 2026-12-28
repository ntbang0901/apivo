//! OAuth 2.0: builds each request of the grant types and reads the answers.
//!
//! This crate sends nothing. The caller sends with the engine's HTTP client, so proxies, certificates and TLS
//! settings apply to getting tokens as to ordinary requests.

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

/// The `oauth2` type in `Auth`.
pub const KIND: &str = "oauth2";
