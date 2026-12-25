//! Chọn proxy cho từng URL và mở đường qua proxy.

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
    /// `Proxy-Authorization` người dùng gõ trong request, thắng tên và mật khẩu trong cấu hình.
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

    /// Địa chỉ để hiện cho người dùng, không bao giờ kèm mật khẩu.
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

    /// Request `http://` đi qua proxy HTTP thì gửi thẳng cho proxy, không cần đường hầm.
    pub fn forwards(&self, is_tls: bool) -> bool {
        self.kind == ProxyKind::Http && !self.tunnel && !is_tls
    }

    /// Giá trị của `Proxy-Authorization`.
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
