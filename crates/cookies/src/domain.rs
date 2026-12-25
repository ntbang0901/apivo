use std::borrow::Cow;
use std::net::IpAddr;

use s1post_core::WireUrl;
use url::Host;

/// Dạng dùng để so sánh: chữ thường, punycode, IPv6 không có ngoặc vuông.
pub(crate) fn canonical(domain: &str) -> Option<String> {
    match Host::parse(domain).ok()? {
        Host::Domain(name) => Some(name),
        Host::Ipv4(ip) => Some(ip.to_string()),
        Host::Ipv6(ip) => Some(ip.to_string()),
    }
}

pub(crate) fn is_ip(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok()
}

/// RFC 6265 mục 5.1.3.
pub(crate) fn domain_match(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    host.strip_suffix(domain)
        .is_some_and(|rest| rest.ends_with('.'))
        && !is_ip(host)
}

/// Tên miền mà nhiều chủ khác nhau cùng đăng ký bên dưới, như `co.uk` hay `github.io`.
/// Tên một nhãn như `localhost` cũng tính.
pub(crate) fn is_public_suffix(domain: &str) -> bool {
    if is_ip(domain) {
        return false;
    }
    if psl::suffix_str(domain) == Some(domain) {
        return true;
    }
    // Danh sách có luật như `*.kobe.jp`: riêng `kobe.jp` không bị luật đó bắt, nhưng cookie đặt
    // cho nó vẫn đi tới mọi tên miền con thuộc các chủ khác nhau.
    let child = format!("x.{domain}");
    psl::suffix_str(&child) == Some(child.as_str())
}

/// RFC 6265 mục 5.1.4.
pub(crate) fn default_path(path: &str) -> &str {
    match path.rfind('/') {
        Some(at) if at > 0 && path.starts_with('/') => &path[..at],
        _ => "/",
    }
}

/// RFC 6265 mục 5.1.4.
pub(crate) fn path_match(path: &str, cookie_path: &str) -> bool {
    path.strip_prefix(cookie_path)
        .is_some_and(|rest| rest.is_empty() || cookie_path.ends_with('/') || rest.starts_with('/'))
}

/// Path như nó nằm trong dòng đầu của request: dấu cách và chữ ngoài ASCII đã mã hóa phần trăm.
/// Server hay ghi `Path` chưa mã hóa, nên phải đưa về cùng dạng rồi mới so.
pub(crate) fn encoded_path(path: &str) -> Cow<'_, str> {
    if path.bytes().all(|b| b.is_ascii_graphic()) {
        return path.into();
    }
    let mut out = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_graphic() {
            out.push(byte.into());
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out.into()
}

/// Nơi được nhận cookie `Secure`. Trình duyệt và Postman coi máy này là an toàn dù không có TLS.
pub(crate) fn is_secure(url: &WireUrl, host: &str) -> bool {
    url.is_tls()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_path_drops_the_last_segment() {
        for (path, want) in [
            ("/", "/"),
            ("/x", "/"),
            ("/x/", "/x"),
            ("/x/y/z", "/x/y"),
            ("", "/"),
        ] {
            assert_eq!(default_path(path), want, "{path}");
        }
    }

    #[test]
    fn path_match_stops_at_segments() {
        for (path, cookie, want) in [
            ("/a", "/a", true),
            ("/a/b", "/a", true),
            ("/ab", "/a", false),
            ("/a/b", "/a/", true),
            ("/a", "/a/", false),
            ("/a", "/", true),
            ("/A", "/a", false),
        ] {
            assert_eq!(path_match(path, cookie), want, "{path} {cookie}");
        }
    }
}
