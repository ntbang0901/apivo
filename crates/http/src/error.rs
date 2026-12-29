use std::{fmt, io, path::PathBuf, time::Duration};

use apivo_core::Hop;

use crate::Barred;

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("could not resolve {host}: {reason}")]
    Dns { host: String, reason: String },
    #[error("could not connect to {address}: {}", explain(source))]
    Connect { address: String, source: io::Error },
    #[error("TLS handshake with {host} failed: {reason}")]
    Tls { host: String, reason: String },
    /// The certificate differs from the pinned fingerprint. `seen` is empty when the server sends none.
    #[error("the server at this address presented a certificate other than the pinned one")]
    WrongServer { seen: Option<[u8; 32]> },
    #[error("proxy {proxy} failed: {reason}")]
    Proxy { proxy: String, reason: String },
    /// `connecting` means the time ran out while still connecting, so the server received nothing.
    #[error("{}", silence(*limit, *connecting))]
    Timeout { limit: Duration, connecting: bool },
    #[error("more than {max} redirects")]
    TooManyRedirects { max: u32 },
    #[error("the server sent an invalid HTTP response: {0}")]
    Protocol(String),
    #[error("the server closed the connection before the response was complete")]
    Closed,
    #[error("receiving was stopped")]
    Stopped,
    #[error("the response is larger than the limit of {}", size(*limit))]
    BodyTooLarge { limit: u64 },
    #[error("the response headers are larger than the limit of {}", size(*limit as u64))]
    HeadersTooLarge { limit: usize },
    #[error("{}", barred(.0))]
    Barred(Barred),
    #[error("the request could not be sent: {0}")]
    InvalidRequest(String),
    #[error("could not read {path}: {}", explain(source))]
    File { path: PathBuf, source: io::Error },
    #[error("network error: {}", explain(.0))]
    Io(#[from] io::Error),
}

impl HttpError {
    /// Node-style error codes (`ECONNREFUSED`, `ENOTFOUND`, `ETIMEDOUT`…): old scripts compare against them.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Dns { .. } => "ENOTFOUND",
            Self::Connect { source, .. } | Self::File { source, .. } | Self::Io(source) => {
                io_code(source)
            }
            Self::Tls { reason, .. } => tagged_code(reason).unwrap_or("EPROTO"),
            Self::WrongServer { .. } => "CERT_UNTRUSTED",
            Self::Proxy { reason, .. } => tagged_code(reason).unwrap_or("ECONNRESET"),
            Self::Timeout {
                connecting: true, ..
            } => "ETIMEDOUT",
            Self::Timeout { .. } => "ESOCKETTIMEDOUT",
            Self::TooManyRedirects { .. } => "ERR_TOO_MANY_REDIRECTS",
            Self::Protocol(reason) => tagged_code(reason).unwrap_or("HPE_INVALID_CONSTANT"),
            Self::Closed => "ECONNRESET",
            Self::Stopped => "ECONNABORTED",
            Self::BodyTooLarge { .. } => "ERR_BODY_TOO_LARGE",
            Self::HeadersTooLarge { .. } => "HPE_HEADER_OVERFLOW",
            Self::Barred(_) => "ERR_SECRET_BARRED",
            Self::InvalidRequest(reason) => tagged_code(reason).unwrap_or("ERR_INVALID_ARG_VALUE"),
        }
    }

    pub(crate) fn protocol(reason: &str, code: &str) -> Self {
        Self::Protocol(tagged(reason, code))
    }
}

fn barred(
    Barred {
        secret,
        host,
        redirected,
    }: &Barred,
) -> String {
    // Names in braces are variables, and an empty name is the address itself.
    if secret.is_empty() {
        return format!("{host} has not been approved, so the request was not sent there");
    }
    if secret.starts_with("{{") {
        return format!(
            "you have never sent \"{secret}\" to {host}, so the request was not sent there"
        );
    }
    if *redirected {
        format!(
            "the server redirected to {host}, which \"{secret}\" from the vault may not be sent to, so the request stopped here"
        )
    } else {
        format!(
            "\"{secret}\" from the vault may not be sent to {host}, so the request was not sent"
        )
    }
}

fn silence(limit: Duration, connecting: bool) -> String {
    let limit = limit.as_millis();
    if connecting {
        format!("could not connect within {limit} ms")
    } else {
        format!("the server sent nothing for more than {limit} ms")
    }
}

/// Common operating system errors, worded for people who do not know them.
pub(crate) fn explain(error: &io::Error) -> String {
    use io::ErrorKind as K;
    let text = match error.kind() {
        K::ConnectionRefused => {
            "the connection was refused; check that something is listening on that port"
        }
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe | K::UnexpectedEof => {
            "the other side dropped the connection"
        }
        K::TimedOut => "no response",
        K::HostUnreachable => "the host is unreachable; it may be off or on another network",
        K::NetworkUnreachable => "the network is unreachable; check your connection or VPN",
        K::AddrNotAvailable => "no free local port, or this address cannot be used",
        K::NotFound => "no such file",
        K::PermissionDenied => "permission denied",
        K::IsADirectory => "this is a folder, not a file",
        _ => return error.to_string(),
    };
    text.to_owned()
}

/// Same units as the size limit setting: 1 KB is 1000 bytes.
fn size(bytes: u64) -> String {
    match bytes {
        n if n >= 1_000_000 => format!("{} MB", tenths(n, 1_000_000)),
        n if n >= 1_000 => format!("{} KB", tenths(n, 1_000)),
        n => apivo_core::plural(n, "byte"),
    }
}

fn tenths(bytes: u64, unit: u64) -> f64 {
    (bytes as f64 / unit as f64 * 10.0).round() / 10.0
}

fn io_code(error: &io::Error) -> &'static str {
    use io::ErrorKind as K;
    match error.kind() {
        K::ConnectionRefused => "ECONNREFUSED",
        K::ConnectionReset | K::UnexpectedEof => "ECONNRESET",
        K::ConnectionAborted => "ECONNABORTED",
        K::TimedOut => "ETIMEDOUT",
        K::HostUnreachable => "EHOSTUNREACH",
        K::NetworkUnreachable => "ENETUNREACH",
        K::AddrNotAvailable => "EADDRNOTAVAIL",
        K::BrokenPipe => "EPIPE",
        K::NotFound => "ENOENT",
        K::PermissionDenied => "EACCES",
        K::IsADirectory => "EISDIR",
        _ => "EIO",
    }
}

/// The code sits in parentheses at the end of the message, so people can look it up and `code()` can read it back.
pub(crate) fn tagged(reason: &str, code: &str) -> String {
    debug_assert!(CODES.contains(&code), "{code} is not in the table");
    format!("{reason} ({code})")
}

fn tagged_code(reason: &str) -> Option<&'static str> {
    let (_, code) = reason.strip_suffix(')')?.rsplit_once('(')?;
    CODES.iter().copied().find(|known| *known == code)
}

const CODES: &[&str] = &[
    "CERT_HAS_EXPIRED",
    "CERT_NOT_YET_VALID",
    "CERT_REVOKED",
    "CERT_SIGNATURE_FAILURE",
    "CERT_UNTRUSTED",
    "DEPTH_ZERO_SELF_SIGNED_CERT",
    "ECONNRESET",
    "ENOTFOUND",
    "EPROTO",
    "ERR_HTTP2_ERROR",
    "ERR_HTTP2_SESSION_ERROR",
    "ERR_HTTP2_STREAM_ERROR",
    "ERR_INVALID_CHAR",
    "ERR_INVALID_HTTP_TOKEN",
    "ERR_INVALID_PROTOCOL",
    "ERR_INVALID_URL",
    "ERR_SOCKET_BAD_PORT",
    "ERR_TLS_CERT_ALTNAME_INVALID",
    "ERR_UNESCAPED_CHARACTERS",
    "HPE_CR_EXPECTED",
    "HPE_INVALID_CHUNK_SIZE",
    "HPE_INVALID_CONSTANT",
    "HPE_INVALID_CONTENT_LENGTH",
    "HPE_INVALID_HEADER_TOKEN",
    "HPE_INVALID_STATUS",
    "HPE_UNEXPECTED_CONTENT_LENGTH",
    "SELF_SIGNED_CERT_IN_CHAIN",
    "UNABLE_TO_GET_ISSUER_CERT",
    "UNABLE_TO_GET_ISSUER_CERT_LOCALLY",
    "UNABLE_TO_VERIFY_LEAF_SIGNATURE",
];

/// A failed send. `hops` keeps the exchanges that did happen, so the console can still show them.
///
/// When the response headers arrived but the body was cut off, the last hop still has a `response` with
/// the body received up to that point.
#[derive(thiserror::Error)]
#[error("{error}")]
pub struct SendError {
    #[source]
    pub error: HttpError,
    pub hops: Vec<Hop>,
}

/// Hop headers may hold passwords, and errors tend to be printed straight into logs.
impl fmt::Debug for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendError")
            .field("error", &self.error)
            .field("hops", &self.hops.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_read_back_from_the_reason() {
        let expired = tagged("the certificate expired (yesterday)", "CERT_HAS_EXPIRED");
        let tls = |reason: &str| HttpError::Tls {
            host: "h".into(),
            reason: reason.into(),
        };
        assert_eq!(tls(&expired).code(), "CERT_HAS_EXPIRED");
        assert_eq!(tls("the server went quiet (odd)").code(), "EPROTO");
        assert_eq!(
            HttpError::Protocol("x".into()).code(),
            "HPE_INVALID_CONSTANT"
        );
    }

    #[test]
    fn io_errors_use_node_names() {
        let refused = HttpError::Connect {
            address: "a".into(),
            source: io::ErrorKind::ConnectionRefused.into(),
        };
        assert_eq!(refused.code(), "ECONNREFUSED");
        assert_eq!(
            HttpError::Io(io::ErrorKind::TimedOut.into()).code(),
            "ETIMEDOUT"
        );
    }

    #[test]
    fn limits_and_system_errors_are_easy_to_read() {
        for (error, text) in [
            (
                HttpError::BodyTooLarge { limit: 8_388_608 },
                "limit of 8.4 MB",
            ),
            (
                HttpError::HeadersTooLarge { limit: 64_000 },
                "limit of 64 KB",
            ),
            (HttpError::BodyTooLarge { limit: 20 }, "limit of 20 bytes"),
        ] {
            assert!(error.to_string().ends_with(text), "{error}");
        }
        // 61 is ECONNREFUSED on macOS, 111 on Linux.
        let number = if cfg!(target_os = "macos") { 61 } else { 111 };
        let refused = HttpError::Connect {
            address: "a".into(),
            source: io::Error::from_raw_os_error(number),
        };
        assert!(refused.to_string().contains("refused"), "{refused}");
    }
}
