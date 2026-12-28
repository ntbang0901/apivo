use std::fmt;

use serde::{Deserialize, Serialize};

/// An encoded URL, exactly as it will be sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireUrl {
    /// Lowercase: `http`, `https`, `ws`, `wss`.
    pub scheme: String,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Punycode. IPv6 without brackets.
    pub host: String,
    /// `None` when the URL names no port.
    pub port: Option<u16>,
    /// Always starts with `/`.
    pub path: String,
    /// Without the `?`. An empty string means the URL ends with `?`.
    pub query: Option<String>,
    /// Without the `#`. Never sent to the server.
    pub fragment: Option<String>,
}

impl WireUrl {
    pub fn is_tls(&self) -> bool {
        matches!(self.scheme.as_str(), "https" | "wss")
    }

    pub fn default_port(&self) -> u16 {
        if self.is_tls() { 443 } else { 80 }
    }

    pub fn effective_port(&self) -> u16 {
        self.port.unwrap_or_else(|| self.default_port())
    }

    /// The `Host` header value: default port dropped, IPv6 bracketed.
    pub fn host_header(&self) -> String {
        match self.port {
            Some(port) if port != self.default_port() => {
                format!("{}:{port}", self.bracketed_host())
            }
            _ => self.bracketed_host(),
        }
    }

    /// Everything after the host, for the request line.
    pub fn target(&self) -> String {
        match &self.query {
            Some(query) => format!("{}?{query}", self.path),
            None => self.path.clone(),
        }
    }

    pub fn origin(&self) -> String {
        format!("{}://{}", self.scheme, self.host_header())
    }

    /// Same scheme, host and port. Decides whether sensitive headers survive a redirect.
    pub fn same_origin(&self, other: &WireUrl) -> bool {
        self.scheme == other.scheme
            && self.host.eq_ignore_ascii_case(&other.host)
            && self.effective_port() == other.effective_port()
    }

    /// IPv6 in brackets.
    pub fn bracketed_host(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        }
    }
}

/// The full URL without user name and password, since this string reaches logs and reports.
impl fmt::Display for WireUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.origin(), self.target())?;
        match &self.fragment {
            Some(fragment) => write!(f, "#{fragment}"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(scheme: &str, host: &str, port: Option<u16>) -> WireUrl {
        WireUrl {
            scheme: scheme.into(),
            username: Some("me".into()),
            password: Some("secret".into()),
            host: host.into(),
            port,
            path: "/a".into(),
            query: Some("b=1".into()),
            fragment: None,
        }
    }

    #[test]
    fn host_header_drops_only_the_default_port() {
        assert_eq!(url("http", "h.com", Some(80)).host_header(), "h.com");
        assert_eq!(url("https", "h.com", Some(80)).host_header(), "h.com:80");
        assert_eq!(url("https", "h.com", None).host_header(), "h.com");
    }

    #[test]
    fn ipv6_host_gets_brackets() {
        assert_eq!(url("http", "::1", Some(3000)).host_header(), "[::1]:3000");
    }

    #[test]
    fn target_keeps_an_empty_query() {
        let mut u = url("http", "h.com", None);
        assert_eq!(u.target(), "/a?b=1");
        u.query = Some(String::new());
        assert_eq!(u.target(), "/a?");
        u.query = None;
        assert_eq!(u.target(), "/a");
    }

    #[test]
    fn same_origin_compares_the_effective_port() {
        assert!(url("http", "h.com", None).same_origin(&url("http", "H.com", Some(80))));
        assert!(!url("http", "h.com", None).same_origin(&url("https", "h.com", None)));
        assert!(!url("http", "h.com", None).same_origin(&url("http", "h.com", Some(81))));
    }

    #[test]
    fn display_never_shows_credentials() {
        let shown = url("https", "h.com", Some(8443)).to_string();
        assert_eq!(shown, "https://h.com:8443/a?b=1");
    }
}
