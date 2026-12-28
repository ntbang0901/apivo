//! Reads a short proxy address, `http://user:password@host:port`; missing parts take the defaults.

use crate::{ProxyKind, ProxyRule, location::percent_decode, pattern::split_port};

impl ProxyRule {
    /// A rule for every URL. The error is a reason written for people and never contains the password.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (scheme, rest) = text.split_once("://").unwrap_or(("http", text));
        // Split off the name and password first, because an unencoded password may contain / # ? and @.
        let (login, rest) = match rest.rsplit_once('@') {
            Some((login, rest)) => (Some(login), rest),
            None => (None, rest),
        };
        let address = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let (host, port) = split_port(address);
        let (kind, default_port) = match scheme.to_ascii_lowercase().as_str() {
            "http" => (ProxyKind::Http, 80),
            "socks4" => (ProxyKind::Socks4, 1080),
            "socks4a" => (ProxyKind::Socks4a, 1080),
            "socks5" | "socks" => (ProxyKind::Socks5, 1080),
            "socks5h" => (ProxyKind::Socks5h, 1080),
            "https" => return Err("uses https://, and TLS to a proxy is not supported".into()),
            other => {
                let other = other.escape_debug();
                return Err(format!(
                    "uses {other}://, and only http://, socks4:// and socks5:// are supported"
                ));
            }
        };
        if host.is_empty() {
            return Err("has no host name".into());
        }
        let port = match port {
            None | Some("") => default_port,
            // Do not print what follows the colon: with a forgotten @, that is the password.
            Some(port) => port.parse().map_err(|_| "has an invalid port")?,
        };
        let host = match url::Host::parse(host) {
            Ok(url::Host::Ipv6(ip)) => ip.to_string(),
            Ok(host) => host.to_string(),
            Err(_) => return Err("has an invalid host name".into()),
        };
        let decode = |text: &str| String::from_utf8_lossy(&percent_decode(text)).into_owned();
        let login = login.map(|login| login.split_once(':').unwrap_or((login, "")));
        Ok(Self {
            matches: vec![],
            bypass: vec![],
            kind,
            host,
            port,
            username: login.map(|(name, _)| decode(name)),
            password: login.map(|(_, password)| decode(password)),
            tunnel: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_parts_have_defaults() {
        for (text, kind, host, port) in [
            ("127.0.0.1:8080", ProxyKind::Http, "127.0.0.1", 8080),
            ("http://P.test/", ProxyKind::Http, "p.test", 80),
            ("socks5://p.test:", ProxyKind::Socks5, "p.test", 1080),
            ("socks5h://[::1]:9", ProxyKind::Socks5h, "::1", 9),
            ("SOCKS4a://p.test:1", ProxyKind::Socks4a, "p.test", 1),
        ] {
            let rule = ProxyRule::parse(text).unwrap();
            assert_eq!((rule.kind, &*rule.host, rule.port), (kind, host, port));
            assert_eq!((rule.username, rule.password), (None, None));
        }
    }

    #[test]
    fn passwords_may_contain_anything() {
        for (login, name, password) in [
            ("me:s3cret", "me", "s3cret"),
            ("a%40b:m%3At", "a@b", "m:t"),
            ("me:pa/ss#x?y@z", "me", "pa/ss#x?y@z"),
            ("me", "me", ""),
        ] {
            let rule = ProxyRule::parse(&format!("http://{login}@proxy.test:3128")).unwrap();
            assert_eq!((&*rule.host, rule.port), ("proxy.test", 3128), "{login}");
            assert_eq!(rule.username.as_deref(), Some(name));
            assert_eq!(rule.password.as_deref(), Some(password));
        }
    }

    #[test]
    fn errors_never_show_the_password() {
        for text in [
            "",
            "http://",
            "https://me:s3cret@h",
            "gopher://me:s3cret@h",
            "http://me:s3cret@h:x",
            "http://me:s3cret@h:99999",
            "http://me:s3/cret@",
            "http://me:s3cret@a b",
            // The part after @ was forgotten.
            "http://me:s3cret",
            "me:s3cret",
        ] {
            let error = ProxyRule::parse(text).unwrap_err();
            assert!(!error.contains("s3") && !error.contains("cret"), "{error}");
        }
    }
}
