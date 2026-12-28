//! URL patterns for client certificates and proxies, in Postman's syntax (`https://*.example.com:443/*`)
//! but more lenient: the scheme, port and path are all optional.

use s1post_core::WireUrl;

use crate::net::normalize;

#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    schemes: Schemes,
    host: String,
    port: Port,
    path: String,
}

#[derive(Clone, Copy, Debug)]
enum Schemes {
    Any,
    Plain,
    Tls,
    None,
}

#[derive(Clone, Copy, Debug)]
enum Port {
    Any,
    /// The default port of the scheme.
    Default,
    Exact(u16),
    Never,
}

impl Pattern {
    pub fn parse(text: &str) -> Self {
        let text = text.trim();
        if text.is_empty() || text == "<all_urls>" {
            return Self {
                schemes: Schemes::Any,
                host: "*".into(),
                port: Port::Any,
                path: "*".into(),
            };
        }
        let (scheme, rest) = match text.split_once("://") {
            Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
            None => (None, text),
        };
        let (authority, path) = match rest.find('/') {
            Some(at) => (&rest[..at], &rest[at..]),
            None => (rest, "*"),
        };
        let (host, port) = split_port(authority);
        Self {
            schemes: schemes(scheme.as_deref()),
            host: normalize(host.trim_matches(['[', ']'])),
            port: match port {
                None if scheme.is_some() => Port::Default,
                None | Some("*") => Port::Any,
                Some(port) => port.parse().map_or(Port::Never, Port::Exact),
            },
            path: path.into(),
        }
    }

    pub fn matches(&self, url: &WireUrl) -> bool {
        let scheme = match self.schemes {
            Schemes::Any => true,
            Schemes::Plain => !url.is_tls(),
            Schemes::Tls => url.is_tls(),
            Schemes::None => false,
        };
        let port = url.effective_port();
        scheme
            && match self.port {
                Port::Any => true,
                Port::Default => port == url.default_port(),
                Port::Exact(wanted) => port == wanted,
                Port::Never => false,
            }
            && host_matches(&self.host, &url.host)
            && (glob(&self.path, &url.path) || glob(&self.path, &url.target()))
    }
}

/// An empty list means every URL.
pub(crate) fn any_matches(patterns: &[Pattern], url: &WireUrl) -> bool {
    patterns.is_empty() || patterns.iter().any(|p| p.matches(url))
}

fn schemes(text: Option<&str>) -> Schemes {
    let has =
        |names: &[&str]| text.is_none_or(|t| t.split('+').any(|s| s == "*" || names.contains(&s)));
    match (
        has(&["http", "ws", "grpc"]),
        has(&["https", "wss", "grpcs"]),
    ) {
        (true, true) => Schemes::Any,
        (true, false) => Schemes::Plain,
        (false, true) => Schemes::Tls,
        (false, false) => Schemes::None,
    }
}

/// Splits off the port without mistaking the colons of IPv6 for it.
pub(crate) fn split_port(authority: &str) -> (&str, Option<&str>) {
    match authority.rsplit_once(':') {
        Some((host, port)) if host.ends_with(']') || !host.contains(':') => (host, Some(port)),
        _ => (authority, None),
    }
}

/// `*.example.com` also matches `example.com`, as in Postman.
pub(crate) fn host_matches(pattern: &str, host: &str) -> bool {
    let host = normalize(host);
    glob(pattern, &host)
        || pattern
            .strip_prefix("*.")
            .is_some_and(|rest| glob(rest, &host))
}

/// Matches with `*` as any string. Not recursive, so patterns with many `*` stay fast.
fn glob(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let Some(last) = parts.next_back() else {
        return rest.is_empty();
    };
    for part in parts {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> WireUrl {
        let (scheme, rest) = text.split_once("://").unwrap();
        let (authority, path) = rest.split_at(rest.find('/').unwrap());
        let (host, port) = split_port(authority);
        WireUrl {
            scheme: scheme.into(),
            username: None,
            password: None,
            host: host.trim_matches(['[', ']']).into(),
            port: port.map(|p| p.parse().unwrap()),
            path: path.into(),
            query: None,
            fragment: None,
        }
    }

    /// The result column comes from Postman (`UrlMatchPattern.test`).
    #[test]
    fn agrees_with_postman_on_its_own_patterns() {
        let urls = [
            "https://example.com/",
            "https://a.example.com/x",
            "https://a.b.example.com:443/x",
            "https://example.com:8443/v1/a",
            "http://example.com/",
            "https://api.foo.com/v1",
            "https://10.0.0.1/",
        ];
        for (pattern, expected) in [
            ("https://*.example.com:443/*", "1110000"),
            ("https://*.example.com/*", "1110000"),
            ("https://example.com/*", "1000000"),
            ("*://*:*/*", "1111111"),
            ("http+https://*:*/*", "1111111"),
            ("https://example.com:8443/*", "0001000"),
            ("https://example.com:*/*", "1001000"),
            ("https://*/*", "1110011"),
            ("https://example.com/v1/*", "0000000"),
            ("<all_urls>", "1111111"),
            ("", "1111111"),
        ] {
            let pattern_ = Pattern::parse(pattern);
            let got: String = urls
                .iter()
                .map(|u| if pattern_.matches(&url(u)) { '1' } else { '0' })
                .collect();
            assert_eq!(got, expected, "{pattern}");
        }
    }

    #[test]
    fn accepts_shorter_forms_and_ipv6() {
        for (pattern, target, expected) in [
            ("example.com", "http://example.com:81/a", true),
            ("example.com", "https://x.example.com/", false),
            ("example.com:8443", "https://example.com:8443/", true),
            ("example.com:8443", "https://example.com/", false),
            ("https://example.com", "https://example.com/a", true),
            ("https://EXAMPLE.com/*", "https://example.COM/a", true),
            ("https://api.*.com/*", "https://api.foo.com/", true),
            ("https://[::1]:8443/*", "https://[::1]:8443/", true),
            ("[::1]", "https://[::1]:8443/", true),
            ("ftp://*/*", "http://a/", false),
            ("wss://a/*", "https://a/", true),
            ("http://a:nope/*", "http://a/", false),
        ] {
            assert_eq!(
                Pattern::parse(pattern).matches(&url(target)),
                expected,
                "{pattern} {target}"
            );
        }
    }

    #[test]
    fn glob_handles_overlaps() {
        assert!(glob("a*a", "aba") && !glob("a*a", "a"));
        assert!(glob("*b*b", "bxb") && !glob("*b*b", "b"));
        assert!(glob("**", "") && !glob("", "x"));
    }
}
