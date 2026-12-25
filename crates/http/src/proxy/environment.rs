use s1post_core::WireUrl;

use super::{
    Proxy,
    bypass::{Style, bypasses},
};
use crate::{HttpError, ProxyKind, location::percent_decode, pattern::split_port};

/// Biến môi trường về proxy, đọc một lần lúc tạo client.
#[derive(Default)]
pub(super) struct Environment {
    http: Option<String>,
    https: Option<String>,
    no_proxy: Vec<String>,
}

impl Environment {
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Self {
        // Bản viết thường được ưu tiên, giống curl.
        let any = |name: &str| {
            get(&name.to_lowercase())
                .or_else(|| get(name))
                .filter(|value| !value.trim().is_empty())
        };
        let all = any("ALL_PROXY");
        let list = any("NO_PROXY").unwrap_or_default();
        Self {
            http: any("HTTP_PROXY").or_else(|| all.clone()),
            https: any("HTTPS_PROXY").or(all),
            no_proxy: list
                .split([',', ' '])
                .map(|entry| entry.trim().to_owned())
                .filter(|entry| !entry.is_empty())
                .collect(),
        }
    }

    pub fn choose(&self, url: &WireUrl) -> Result<Option<Proxy>, HttpError> {
        let value = if url.is_tls() {
            &self.https
        } else {
            &self.http
        };
        match value {
            Some(value) if !bypasses(&self.no_proxy, url, Style::Suffix) => parse(value).map(Some),
            _ => Ok(None),
        }
    }
}

/// `http://user:pass@host:port`, thiếu phần nào thì theo mặc định.
fn parse(value: &str) -> Result<Proxy, HttpError> {
    let value = value.trim();
    let (scheme, rest) = value.split_once("://").unwrap_or(("http", value));
    let authority = rest.split('/').next().unwrap_or_default();
    let (user, address) = match authority.rsplit_once('@') {
        Some((user, address)) => (Some(user), address),
        None => (None, authority),
    };
    let (host, port) = split_port(address);
    let host = host.trim_matches(['[', ']']);
    // Chỉ in địa chỉ: phần trước @ là mật khẩu.
    let fail = |reason: &str| HttpError::Proxy {
        proxy: address.escape_debug().to_string(),
        reason: format!("biến môi trường về proxy {reason}"),
    };
    let (kind, default_port) = match scheme.to_ascii_lowercase().as_str() {
        "http" => (ProxyKind::Http, 80),
        "socks4" => (ProxyKind::Socks4, 1080),
        "socks4a" => (ProxyKind::Socks4a, 1080),
        "socks5" | "socks" => (ProxyKind::Socks5, 1080),
        "socks5h" => (ProxyKind::Socks5h, 1080),
        "https" => return Err(fail("dùng https://, chưa hỗ trợ nối TLS tới proxy")),
        _ => return Err(fail("có giao thức lạ")),
    };
    if host.is_empty() {
        return Err(fail("thiếu địa chỉ"));
    }
    let port = match port {
        None | Some("") => default_port,
        Some(port) => port.parse().map_err(|_| fail("có cổng không hợp lệ"))?,
    };
    let decode = |text: &str| String::from_utf8_lossy(&percent_decode(text)).into_owned();
    let (username, password) = match user.map(|u| u.split_once(':').unwrap_or((u, ""))) {
        Some((name, password)) => (Some(decode(name)), Some(decode(password))),
        None => (None, None),
    };
    Ok(Proxy {
        kind,
        host: host.to_owned(),
        port,
        username,
        password,
        tunnel: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(pairs: &'static [(&str, &str)]) -> Environment {
        Environment::read(|name| {
            let found = pairs.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.to_string())
        })
    }

    fn url(scheme: &str, host: &str) -> WireUrl {
        WireUrl {
            scheme: scheme.into(),
            username: None,
            password: None,
            host: host.into(),
            port: None,
            path: "/".into(),
            query: None,
            fragment: None,
        }
    }

    fn label(environment: &Environment, scheme: &str, host: &str) -> Option<String> {
        environment
            .choose(&url(scheme, host))
            .unwrap()
            .map(|p| p.label())
    }

    #[test]
    fn picks_by_scheme_then_falls_back_to_all() {
        let env = environment(&[
            ("HTTP_PROXY", "upper:1"),
            ("http_proxy", "lower:2"),
            ("ALL_PROXY", "socks5h://all"),
            ("NO_PROXY", "skip.com, .inner.vn 10.0.0.0/8"),
        ]);
        assert_eq!(label(&env, "http", "a.com").unwrap(), "http://lower:2");
        assert_eq!(label(&env, "https", "a.com").unwrap(), "socks5h://all:1080");
        for host in ["skip.com", "x.skip.com", "x.inner.vn", "10.1.2.3"] {
            assert_eq!(label(&env, "http", host), None, "{host}");
        }
        assert_eq!(
            label(&environment(&[("HTTPS_PROXY", " ")]), "https", "a.com"),
            None
        );
    }

    #[test]
    fn credentials_are_decoded_and_never_shown() {
        let proxy = parse("socks5://me:p%40ss@[::1]:9050/").unwrap();
        assert_eq!((proxy.host.as_str(), proxy.port), ("::1", 9050));
        assert_eq!(proxy.password.as_deref(), Some("p@ss"));
        assert_eq!(proxy.label(), "socks5://[::1]:9050");
        for value in [
            "https://me:s3cret@h",
            "gopher://me:s3cret@h",
            "http://me:s3cret@h:x",
            "http://me:s3cret@",
        ] {
            let error = parse(value).err().unwrap();
            assert!(!format!("{error} {error:?}").contains("s3cret"), "{error}");
        }
    }
}
