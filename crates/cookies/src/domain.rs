use std::borrow::Cow;
use std::net::IpAddr;

use s1post_core::WireUrl;
use url::Host;

/// The form used for comparing: lowercase, punycode, IPv6 without brackets.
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

/// RFC 6265 section 5.1.3.
pub(crate) fn domain_match(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    host.strip_suffix(domain)
        .is_some_and(|rest| rest.ends_with('.'))
        && !is_ip(host)
}

/// A domain under which many different owners register, such as `co.uk` or `github.io`.
/// A single label such as `localhost` counts too.
pub(crate) fn is_public_suffix(domain: &str) -> bool {
    if is_ip(domain) {
        return false;
    }
    if psl::suffix_str(domain) == Some(domain) {
        return true;
    }
    // The list has rules like `*.kobe.jp`: `kobe.jp` itself is not caught by the rule, but a cookie set for
    // it would still reach every subdomain of different owners.
    let child = format!("x.{domain}");
    psl::suffix_str(&child) == Some(child.as_str())
}

/// RFC 6265 section 5.1.4.
pub(crate) fn default_path(path: &str) -> &str {
    match path.rfind('/') {
        Some(at) if at > 0 && path.starts_with('/') => &path[..at],
        _ => "/",
    }
}

/// RFC 6265 section 5.1.4.
pub(crate) fn path_match(path: &str, cookie_path: &str) -> bool {
    path.strip_prefix(cookie_path)
        .is_some_and(|rest| rest.is_empty() || cookie_path.ends_with('/') || rest.starts_with('/'))
}

/// The path as it appears in the request line: spaces and non-ASCII percent-encoded.
/// Servers often write an unencoded `Path`, so both have to be brought to the same form before comparing.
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

/// Where `Secure` cookies may go. Browsers treat this machine as secure even without TLS.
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
