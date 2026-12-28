//! The part shared by every gRPC stream: connecting with its own limit, reading headers, messages for connect errors.

use std::time::Duration;

use s1post_core::{Headers, Request};
use s1post_grpc::status::{self, Reported};
use s1post_http::{Client, Duplex, HttpError, SendOptions};

/// From DNS lookup to the TLS handshake.
pub const CONNECT: Duration = Duration::from_secs(30);

pub const NOT_TLS: &str = "this server does not use TLS";
pub const NEEDS_TLS: &str = "the server closed the connection at once; it may require TLS";
pub const WEB_PAGE: &str = "this address responds like a web page, not gRPC";

#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("{NOT_TLS}")]
    NotTls,
    #[error("{WEB_PAGE}")]
    NotHttp2,
    #[error("{NEEDS_TLS}")]
    NeedsTls,
    #[error(transparent)]
    Http(#[from] HttpError),
}

pub async fn open(
    client: &Client,
    request: Request,
    options: &SendOptions,
) -> Result<Duplex, ConnectError> {
    let tls = request.url.is_tls();
    let opening = tokio::time::timeout(CONNECT, client.open(request, options));
    let Ok(opened) = opening.await else {
        return Err(ConnectError::Http(HttpError::Timeout {
            limit: CONNECT,
            connecting: true,
        }));
    };
    opened.map_err(|error| match &error {
        HttpError::Tls { reason, .. } if tls && is_plain_reply(reason) => ConnectError::NotTls,
        HttpError::Protocol(reason) if reason.contains("does not speak HTTP/2") => {
            ConnectError::NotHttp2
        }
        // A server requiring TLS sometimes closes during the HTTP/2 greeting, sometimes only on the request.
        _ => match silent_server(&error, tls) {
            Some(NEEDS_TLS) => ConnectError::NeedsTls,
            _ => ConnectError::Http(error),
        },
    })
}

/// The `s1post-http` message for a server that answers a TLS greeting in plain text.
fn is_plain_reply(reason: &str) -> bool {
    reason.contains("does not speak TLS")
}

/// A clearer message when the server has answered nothing and the connection already failed.
pub fn silent_server(error: &HttpError, tls: bool) -> Option<&'static str> {
    match error {
        // The `s1post-http` message for data that is not an HTTP/2 frame.
        HttpError::Protocol(reason) if reason.contains("HTTP/1.1") => Some(WEB_PAGE),
        // A server requiring TLS usually closes as soon as it hears plain text.
        HttpError::Closed | HttpError::Io(_) if !tls => Some(NEEDS_TLS),
        _ => None,
    }
}

pub fn pairs(headers: &Headers) -> impl Iterator<Item = (&str, &str)> {
    headers
        .iter()
        .map(|header| (header.name.as_str(), header.value.as_str()))
}

pub fn reported(headers: &Headers) -> Option<Reported> {
    status::read(pairs(headers))
}

/// The answer is not from a gRPC server: says what it is instead.
pub fn not_grpc(status: u16, headers: &Headers) -> Option<String> {
    let kind = headers.get("content-type").unwrap_or_default();
    let kind = kind.to_ascii_lowercase();
    if status == 200 && kind.starts_with("application/grpc") {
        return None;
    }
    Some(if kind.starts_with("text/html") {
        WEB_PAGE.to_owned()
    } else {
        format!("the server returned HTTP {status}, not a gRPC response")
    })
}
