use std::{fmt, net::IpAddr, path::PathBuf, sync::Arc};

use s1post_core::CookieStore;

/// Settings shared by every request of one client.
#[derive(Clone, Default)]
pub struct ClientConfig {
    /// PEM file with extra trusted CAs, on top of the operating system's.
    pub extra_ca: Vec<PathBuf>,
    /// Picks a client certificate by URL; the first match wins.
    pub client_certs: Vec<ClientCert>,
    /// Writes TLS session keys so Wireshark can decrypt the traffic.
    pub key_log: Option<PathBuf>,
    pub proxy: ProxyConfig,
    /// Forces a host name to one address, like `curl --resolve`.
    pub resolve: Vec<ResolveOverride>,
    pub cookies: Option<Arc<dyn CookieStore>>,
}

#[derive(Clone)]
pub struct ClientCert {
    /// URL pattern such as `https://*.example.com:443/*`. Empty means every URL.
    ///
    /// A pattern with a scheme and no port only matches the default port of that scheme, as in Postman.
    /// Write `:*` for any port.
    pub matches: Vec<String>,
    pub source: CertSource,
    pub passphrase: Option<String>,
}

impl fmt::Debug for ClientCert {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientCert")
            .field("matches", &self.matches)
            .field("source", &self.source)
            .field("passphrase", &hidden(&self.passphrase))
            .finish()
    }
}

#[derive(Clone, Debug)]
pub enum CertSource {
    /// `key` is `None` when the key is in the same file as the certificate.
    Pem {
        cert: PathBuf,
        key: Option<PathBuf>,
    },
    Pfx(PathBuf),
}

#[derive(Clone, Debug, Default)]
pub struct ProxyConfig {
    /// The first matching rule wins, and rules come before environment variables and the system.
    pub rules: Vec<ProxyRule>,
    /// Read `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` in that order, and `NO_PROXY`.
    pub from_environment: bool,
    /// Read the proxy set in macOS System Settings.
    pub from_system: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProxyKind {
    Http,
    Socks4,
    /// The proxy resolves host names.
    Socks4a,
    Socks5,
    /// The proxy resolves host names.
    Socks5h,
}

#[derive(Clone)]
pub struct ProxyRule {
    /// URL pattern. Empty means every URL.
    pub matches: Vec<String>,
    /// URL patterns or host names that do not go through the proxy.
    pub bypass: Vec<String>,
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Always open a `CONNECT` tunnel, even for `http://` URLs.
    pub tunnel: bool,
}

impl fmt::Debug for ProxyRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyRule")
            .field("matches", &self.matches)
            .field("bypass", &self.bypass)
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &hidden(&self.password))
            .field("tunnel", &self.tunnel)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolveOverride {
    pub host: String,
    /// `None` means every port.
    pub port: Option<u16>,
    pub address: IpAddr,
}

fn hidden(secret: &Option<String>) -> Option<&'static str> {
    secret.as_ref().map(|_| "***")
}
