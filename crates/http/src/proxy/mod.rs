//! Picks the proxy for each URL and opens the way through it.

mod address;
mod bypass;
mod choose;
mod connect;
mod environment;
mod socks;
mod system;

pub(crate) use choose::Chooser;
pub(crate) use connect::open_tunnel;

use crate::{ProxyKind, ProxyRule};

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Proxy {
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub tunnel: bool,
    /// A `Proxy-Authorization` typed in the request wins over the name and password in the settings.
    pub typed: Option<String>,
}

impl Proxy {
    pub fn new(rule: &ProxyRule) -> Self {
        Self {
            kind: rule.kind,
            host: rule.host.trim_matches(['[', ']']).to_owned(),
            port: rule.port,
            username: rule.username.clone(),
            password: rule.password.clone(),
            tunnel: rule.tunnel,
            typed: None,
        }
    }

    /// The address shown to the user, never with the password.
    pub fn label(&self) -> String {
        let scheme = match self.kind {
            ProxyKind::Http => "http",
            ProxyKind::Socks4 => "socks4",
            ProxyKind::Socks4a => "socks4a",
            ProxyKind::Socks5 => "socks5",
            ProxyKind::Socks5h => "socks5h",
        };
        format!("{scheme}://{}", bracketed(&self.host, self.port))
    }

    /// An `http://` request through an HTTP proxy goes straight to the proxy, with no tunnel.
    pub fn forwards(&self, is_tls: bool) -> bool {
        self.kind == ProxyKind::Http && !self.tunnel && !is_tls
    }

    /// The value of `Proxy-Authorization`.
    pub fn authorization(&self) -> Option<String> {
        if self.typed.is_some() {
            return self.typed.clone();
        }
        let user = self.username.as_deref()?;
        let pair = format!("{user}:{}", self.password.as_deref().unwrap_or_default());
        Some(format!(
            "Basic {}",
            openssl::base64::encode_block(pair.as_bytes())
        ))
    }
}

fn bracketed(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}
