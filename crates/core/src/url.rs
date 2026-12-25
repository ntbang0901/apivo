use std::fmt;

use serde::{Deserialize, Serialize};

/// URL đã mã hóa xong, đúng như sẽ gửi đi.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireUrl {
    /// Viết thường: `http`, `https`, `ws`, `wss`.
    pub scheme: String,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Đã đổi sang punycode. IPv6 không kèm ngoặc vuông.
    pub host: String,
    /// `None` khi URL không ghi cổng.
    pub port: Option<u16>,
    /// Luôn bắt đầu bằng `/`.
    pub path: String,
    /// Không kèm dấu `?`. Chuỗi rỗng nghĩa là URL kết thúc bằng `?`.
    pub query: Option<String>,
    /// Không kèm dấu `#`. Không bao giờ gửi lên server.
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

    /// Giá trị cho header `Host`: bỏ cổng khi trùng cổng mặc định, IPv6 có ngoặc vuông.
    pub fn host_header(&self) -> String {
        match self.port {
            Some(port) if port != self.default_port() => {
                format!("{}:{port}", self.bracketed_host())
            }
            _ => self.bracketed_host(),
        }
    }

    /// Phần sau host, dùng cho dòng đầu của request.
    pub fn target(&self) -> String {
        match &self.query {
            Some(query) => format!("{}?{query}", self.path),
            None => self.path.clone(),
        }
    }

    pub fn origin(&self) -> String {
        format!("{}://{}", self.scheme, self.host_header())
    }

    /// Cùng scheme, host và cổng. Quyết định có gửi tiếp header nhạy cảm khi redirect hay không.
    pub fn same_origin(&self, other: &WireUrl) -> bool {
        self.scheme == other.scheme
            && self.host.eq_ignore_ascii_case(&other.host)
            && self.effective_port() == other.effective_port()
    }

    /// IPv6 có ngoặc vuông.
    pub fn bracketed_host(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        }
    }
}

/// In URL đầy đủ, trừ tên và mật khẩu: chuỗi này đi vào log và báo cáo.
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
