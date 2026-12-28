use std::{
    fmt,
    net::SocketAddr,
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use serde::{Deserialize, Serialize};

use crate::{Body, Headers, RefusedCookie, WireUrl};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HttpVersion {
    Http10,
    Http11,
    Http2,
}

impl fmt::Display for HttpVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Http10 => "HTTP/1.0",
            Self::Http11 => "HTTP/1.1",
            Self::Http2 => "HTTP/2",
        })
    }
}

/// A request with variables replaced and encoding done, ready to sign and send.
#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub url: WireUrl,
    pub headers: Headers,
    pub body: Body,
}

/// The request exactly as it went on the wire, including headers the engine added.
#[derive(Clone, Debug)]
pub struct SentRequest {
    pub method: String,
    pub url: WireUrl,
    pub version: HttpVersion,
    pub headers: Headers,
    pub body: Body,
    pub header_bytes: u64,
    pub body_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    /// Empty over HTTP/2, which sends no reason phrase.
    pub reason: String,
    pub version: HttpVersion,
    pub headers: Headers,
    pub trailers: Headers,
    /// Decompressed.
    pub body: Bytes,
    pub header_bytes: u64,
    /// Bytes on the wire, before decompression.
    pub body_bytes: u64,
    /// Set when decompression failed; `body` then holds the raw bytes.
    pub decode_error: Option<String>,
}

/// Time per phase. A phase that did not happen (reused connection, no TLS) is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timings {
    pub started_at: SystemTime,
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    pub send: Duration,
    /// From the end of sending to the first byte of the response.
    pub wait: Duration,
    pub download: Duration,
    pub total: Duration,
}

/// One certificate of the chain the server sent. Times are Unix seconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertInfo {
    pub subject: String,
    pub issuer: String,
    pub serial: String,
    pub valid_from: i64,
    pub valid_to: i64,
    pub alt_names: Vec<String>,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TlsInfo {
    pub version: String,
    pub cipher: String,
    pub alpn: Option<String>,
    /// Why the certificate is invalid. Only set when verification is off, since with it on the
    /// connection is refused.
    pub verify_error: Option<String>,
    /// The server's own certificate comes first.
    pub certificates: Vec<CertInfo>,
    /// Set when the server asked for a client certificate.
    pub client: Option<ClientAuth>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientAuth {
    /// The certificate that was sent. `None` when none matches the address. The private key is never
    /// here. Boxed because `Hop` sits on the stack of deeply nested requests.
    pub certificate: Option<Box<CertInfo>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub local: Option<SocketAddr>,
    pub remote: Option<SocketAddr>,
    pub reused: bool,
    /// Proxy address without the password.
    pub proxy: Option<String>,
    pub tls: Option<TlsInfo>,
    /// Name of the mock that answered instead of the host in the URL.
    pub mock: Option<String>,
}

/// One send and receive. Each redirect adds another.
#[derive(Clone, Debug)]
pub struct Hop {
    pub request: SentRequest,
    /// `None` when the failure happened before a response arrived.
    pub response: Option<Response>,
    pub timings: Timings,
    pub connection: Option<Connection>,
    pub refused_cookies: Vec<RefusedCookie>,
    /// Things worth knowing even though the hop did not fail: full sentences with no secrets.
    pub warnings: Vec<String>,
}

/// A successful send. There is at least one hop, and the last one has a response.
#[derive(Clone, Debug)]
pub struct Exchange {
    earlier: Vec<Hop>,
    last: Hop,
    response: Response,
}

impl Exchange {
    /// `None` when there is no hop or the last one has no response.
    pub fn new(mut hops: Vec<Hop>) -> Option<Self> {
        let last = hops.pop()?;
        let response = last.response.clone()?;
        Some(Self {
            earlier: hops,
            last,
            response,
        })
    }

    pub fn response(&self) -> &Response {
        &self.response
    }

    pub fn last(&self) -> &Hop {
        &self.last
    }

    pub fn hops(&self) -> impl Iterator<Item = &Hop> {
        self.earlier.iter().chain(std::iter::once(&self.last))
    }

    /// All hops, redirects included.
    pub fn total_time(&self) -> Duration {
        self.hops().map(|hop| hop.timings.total).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hop(path: &str, status: Option<u16>, millis: u64) -> Hop {
        let url = WireUrl {
            scheme: "http".into(),
            username: None,
            password: None,
            host: "h".into(),
            port: None,
            path: path.into(),
            query: None,
            fragment: None,
        };
        Hop {
            request: SentRequest {
                method: "GET".into(),
                url,
                version: HttpVersion::Http11,
                headers: Headers::new(),
                body: Body::empty(),
                header_bytes: 0,
                body_bytes: 0,
            },
            response: status.map(|status| Response {
                status,
                reason: String::new(),
                version: HttpVersion::Http11,
                headers: Headers::new(),
                trailers: Headers::new(),
                body: Bytes::new(),
                header_bytes: 0,
                body_bytes: 0,
                decode_error: None,
            }),
            timings: Timings {
                started_at: SystemTime::UNIX_EPOCH,
                dns: None,
                tcp: None,
                tls: None,
                send: Duration::ZERO,
                wait: Duration::ZERO,
                download: Duration::ZERO,
                total: Duration::from_millis(millis),
            },
            connection: None,
            refused_cookies: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn last_hop_is_the_answer_and_time_adds_up() {
        let exchange =
            Exchange::new(vec![hop("/a", Some(302), 5), hop("/b", Some(200), 7)]).unwrap();
        assert_eq!(exchange.response().status, 200);
        assert_eq!(exchange.last().request.url.path, "/b");
        assert_eq!(exchange.hops().count(), 2);
        assert_eq!(exchange.total_time(), Duration::from_millis(12));
    }

    #[test]
    fn needs_a_final_response() {
        assert!(Exchange::new(vec![]).is_none());
        assert!(Exchange::new(vec![hop("/a", None, 1)]).is_none());
    }
}
