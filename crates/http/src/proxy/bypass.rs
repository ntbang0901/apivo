use std::net::IpAddr;

use s1post_core::WireUrl;

use crate::{
    net::normalize,
    pattern::{Pattern, host_matches, split_port},
};

/// How to read a bare host name in the bypass list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    /// `example.com` matches only itself.
    Exact,
    /// `example.com` matches its subdomains too, as `NO_PROXY` is usually read.
    Suffix,
}

pub(super) fn bypasses(entries: &[String], url: &WireUrl, style: Style) -> bool {
    entries
        .iter()
        .any(|entry| matches(entry.trim(), url, style))
}

fn matches(entry: &str, url: &WireUrl, style: Style) -> bool {
    if entry.is_empty() {
        return false;
    }
    if entry == "*" {
        return true;
    }
    if entry == "<local>" {
        return !url.host.contains(['.', ':']);
    }
    if entry.contains("://") {
        return Pattern::parse(entry).matches(url);
    }
    if let Some(inside) = in_network(entry, &url.host) {
        return inside;
    }
    let (host, port) = split_port(entry);
    if let Some(port) = port
        && port != "*"
        && port.parse() != Ok(url.effective_port())
    {
        return false;
    }
    let host = normalize(host.trim_matches(['[', ']']));
    if let Some(domain) = host.strip_prefix('.') {
        return host_matches(&format!("*.{domain}"), &url.host);
    }
    host_matches(&host, &url.host)
        || (style == Style::Suffix && host_matches(&format!("*.{host}"), &url.host))
}

/// `10.0.0.0/8`, or `169.254/16` as macOS writes it. `None` when not in this form.
fn in_network(entry: &str, host: &str) -> Option<bool> {
    let (network, bits) = entry.split_once('/')?;
    let bits: u32 = bits.parse().ok()?;
    let mut network = network.to_owned();
    if !network.contains(':') {
        while network.matches('.').count() < 3 {
            network.push_str(".0");
        }
    }
    let same = match (network.parse().ok()?, host.parse()) {
        (IpAddr::V4(network), Ok(IpAddr::V4(host))) => {
            let shift = 32u32.checked_sub(bits)?;
            (u32::from(network) ^ u32::from(host))
                .checked_shr(shift)
                .unwrap_or(0)
                == 0
        }
        (IpAddr::V6(network), Ok(IpAddr::V6(host))) => {
            let shift = 128u32.checked_sub(bits)?;
            (u128::from(network) ^ u128::from(host))
                .checked_shr(shift)
                .unwrap_or(0)
                == 0
        }
        _ => false,
    };
    Some(same)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skips(entry: &str, host: &str, style: Style) -> bool {
        let url = WireUrl {
            scheme: "http".into(),
            username: None,
            password: None,
            host: host.into(),
            port: Some(8080),
            path: "/a".into(),
            query: None,
            fragment: None,
        };
        bypasses(&[entry.to_owned()], &url, style)
    }

    #[test]
    fn names_networks_and_patterns() {
        use Style::*;
        for (entry, host, style, expected) in [
            ("a.com", "a.com", Exact, true),
            ("A.com.", "a.COM", Exact, true),
            ("a.com", "x.a.com", Exact, false),
            ("a.com", "x.a.com", Suffix, true),
            ("a.com", "xa.com", Suffix, false),
            (".a.com", "x.a.com", Exact, true),
            ("*.a.com", "x.a.com", Exact, true),
            ("a.com:8080", "a.com", Exact, true),
            ("a.com:81", "a.com", Exact, false),
            ("*", "any", Exact, true),
            ("", "any", Exact, false),
            ("<local>", "printer", Exact, true),
            ("<local>", "a.com", Exact, false),
            ("10.0.0.0/8", "10.9.9.9", Exact, true),
            ("10.0.0.0/8", "11.0.0.1", Exact, false),
            ("169.254/16", "169.254.3.4", Exact, true),
            ("0.0.0.0/0", "8.8.8.8", Exact, true),
            ("127.0.0.1/32", "127.0.0.2", Exact, false),
            ("fd00::/8", "fd12::1", Exact, true),
            ("10.0.0.0/8", "a.com", Exact, false),
            ("::1", "::1", Suffix, true),
            ("http://a.com:8080/*", "a.com", Exact, true),
            ("https://a.com:8080/*", "a.com", Exact, false),
        ] {
            assert_eq!(skips(entry, host, style), expected, "{entry} {host}");
        }
    }
}
