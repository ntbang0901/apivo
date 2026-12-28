use std::{net::SocketAddr, sync::Arc, time::Duration};

use bytes::Bytes;
use s1post_core::{Headers, Request, WireUrl};

use crate::{Halt, ProxyRule, Upgrade};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VersionChoice {
    /// HTTP/2 when the server agrees through ALPN, otherwise HTTP/1.1.
    #[default]
    Auto,
    Http1,
    /// HTTP/2 only for `https://`. `http://` still uses HTTP/1.1: people who pick HTTP/2 for a real
    /// server often switch the URL to one they are writing on their own machine.
    Http2,
    /// HTTP/2 only. For `http://`, HTTP/2 is sent with prior knowledge.
    Http2Direct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TlsVersion {
    Tls10,
    Tls11,
    Tls12,
    Tls13,
}

/// Which connection this send may use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionUse {
    /// Reuse an idle connection if there is one.
    #[default]
    Shared,
    /// Sends with the same number share one connection that nobody else gets.
    /// NTLM needs this because it authenticates the connection, not each request.
    Pinned(u64),
}

#[derive(Clone)]
pub struct SendOptions {
    pub version: VersionChoice,
    /// How long the server may stay silent. New data or a new redirect hop starts the count again.
    /// `None` means no limit.
    pub timeout: Option<Duration>,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    /// Keep the method and body on every 3xx status. When off, only 307 and 308 keep them.
    pub keep_method_on_redirect: bool,
    /// Still send `Authorization` when redirected to another origin.
    pub keep_authorization_on_redirect: bool,
    pub send_referer_on_redirect: bool,
    pub verify_tls: bool,
    /// SHA-256 of the certificate the server must present. When set, it replaces every name and expiry
    /// check, and not one byte is sent to a different certificate.
    pub pin: Option<[u8; 32]>,
    /// The name used for SNI and to verify the certificate, instead of the host in the URL.
    pub server_name: Option<String>,
    pub disabled_tls: Vec<TlsVersion>,
    /// OpenSSL cipher names, TLS 1.3 suites included. Empty means the defaults.
    pub ciphers: Vec<String>,
    /// Accept responses that break the HTTP/1.1 standard.
    pub lenient: bool,
    /// Counted on the decompressed body. `None` means no limit.
    pub max_body: Option<u64>,
    pub max_headers: Option<usize>,
    /// Send the body with `Transfer-Encoding: chunked` instead of `Content-Length`.
    pub chunked: bool,
    pub use_cookies: bool,
    /// Lowercase names of headers that must not be added automatically. The client looks at `host` and
    /// `content-length`; other names belong to whoever builds the request.
    pub hidden_headers: Vec<String>,
    /// Header names in the order to send them, used to resend the way it was sent before. Headers not
    /// listed go last. Empty means the order in the request.
    pub header_order: Vec<String>,
    pub connection: ConnectionUse,
    /// `None` follows the client configuration.
    pub proxy: Option<ProxyOverride>,
    pub observer: Option<Arc<dyn Observer>>,
    /// Triggering it ends the send with [`HttpError::Stopped`](crate::HttpError::Stopped).
    pub halt: Option<Arc<Halt>>,
    pub guard: Option<Arc<dyn Guard>>,
    /// Asks to switch protocols on this same connection, as WebSocket does.
    pub upgrade: Option<Upgrade>,
    /// Base addresses that are answered somewhere else.
    pub detours: Vec<Detour>,
}

/// A request whose URL is under a base address goes straight to `to` over plain HTTP, without a proxy.
/// Everything else (signatures, cookies, secret rules, reports) still follows the URL in the request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detour {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    /// The path prefix of the base address, with no trailing `/`. It is removed when sending.
    pub base: String,
    pub to: SocketAddr,
    /// The name of whoever answers, recorded in the connection details.
    pub name: String,
}

impl Detour {
    /// The path left after the base address, or `None` when the URL is not under this address.
    fn rest<'a>(&self, url: &'a WireUrl) -> Option<&'a str> {
        let host = |host: &str| host.trim_end_matches('.').to_ascii_lowercase();
        if url.is_tls() != self.tls
            || url.effective_port() != self.port
            || host(&url.host) != host(&self.host)
        {
            return None;
        }
        let rest = url.path.strip_prefix(&self.base)?;
        (rest.is_empty() || rest.starts_with('/')).then_some(rest)
    }
}

/// Who answers instead of this URL. The longest base address wins.
pub(crate) fn detour_of<'a>(detours: &'a [Detour], url: &WireUrl) -> Option<(&'a Detour, String)> {
    let found = detours
        .iter()
        .filter_map(|detour| Some((detour, detour.rest(url)?)));
    let (detour, rest) = found.max_by_key(|(detour, _)| detour.base.len())?;
    let path = if rest.is_empty() { "/" } else { rest };
    let target = match &url.query {
        Some(query) => format!("{path}?{query}"),
        None => path.to_owned(),
    };
    Some((detour, target))
}

impl Default for SendOptions {
    fn default() -> Self {
        Self {
            version: VersionChoice::Auto,
            timeout: None,
            follow_redirects: true,
            max_redirects: 10,
            keep_method_on_redirect: false,
            keep_authorization_on_redirect: false,
            send_referer_on_redirect: true,
            verify_tls: true,
            pin: None,
            server_name: None,
            disabled_tls: vec![],
            ciphers: vec![],
            lenient: false,
            max_body: None,
            max_headers: None,
            chunked: false,
            use_cookies: true,
            hidden_headers: vec![],
            header_order: vec![],
            connection: ConnectionUse::Shared,
            proxy: None,
            observer: None,
            halt: None,
            guard: None,
            upgrade: None,
            detours: vec![],
        }
    }
}

impl SendOptions {
    /// The user turned off adding this header automatically.
    pub fn hides(&self, name: &str) -> bool {
        let hidden = |other: &String| other.eq_ignore_ascii_case(name);
        self.hidden_headers.iter().any(hidden)
    }
}

/// The proxy of one send, including its redirect hops.
#[derive(Clone, Debug)]
pub enum ProxyOverride {
    Direct,
    /// Behind an `Arc` so [`SendOptions`] stays small: it travels through every nested call.
    Via(Arc<ProxyRule>),
}

/// The doorkeeper: asked before every exchange goes out, redirects included.
pub trait Guard: Send + Sync {
    /// Removes from `request` what may not reach the host in its URL and returns a notice. When a part
    /// cannot be removed, the whole exchange is refused. `redirected` means the previous server sent
    /// us here, not the user.
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred>;
}

/// This secret may not be sent to that host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Barred {
    pub secret: String,
    /// The host, with the port when the URL has one.
    pub host: String,
    pub redirected: bool,
}

/// Receives events while sending, to show a long response or an SSE stream as it arrives.
pub trait Observer: Send + Sync {
    fn on_progress(&self, progress: Progress);
}

#[derive(Clone, Debug)]
pub enum Progress {
    /// No idle connection was available, so a new one has to be opened to this server or proxy.
    Connecting { to: String },
    /// Connected and sending has started.
    Sending,
    /// The response headers arrived. Reported once per redirect.
    Started { status: u16, headers: Headers },
    /// A chunk of decompressed body.
    Chunk(Bytes),
}
