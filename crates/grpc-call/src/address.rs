//! Reads the gRPC address the user typed: with a scheme follow it, otherwise guess TLS from the port and host.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use s1post_core::WireUrl;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug)]
pub struct Address {
    /// The scheme is `https` with TLS and `http` without. `path` is what precedes the service name.
    pub url: WireUrl,
    pub reading: Reading,
}

/// How the app reads the address, shown on the lock button next to the address field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcReading")]
pub struct Reading {
    pub tls: bool,
    /// The address states a scheme, so nothing is guessed.
    pub written: bool,
    pub reason: String,
}

pub fn read(text: &str) -> Result<Address, String> {
    let text = text.trim();
    let (scheme, rest) = match text.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
        None => (None, text),
    };
    let written = match scheme.as_deref() {
        None => None,
        Some("grpcs" | "https") => Some(true),
        Some("grpc" | "http") => Some(false),
        Some(_) => {
            return Err("a gRPC address uses grpcs://, grpc://, https:// or http://".into());
        }
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if authority.contains('@') {
        return Err(
            "a gRPC address takes no username or password; set them on the Authorization tab"
                .into(),
        );
    }
    if authority.is_empty() {
        return Err("enter the server address".into());
    }
    let (host, port) = split_port(authority)?;
    let parsed = url::Url::parse(&format!("http://{host}/"))
        .map_err(|_| format!("could not read the host name {host}"))?;
    let host = parsed.host_str().unwrap_or_default();
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let (tls, reason) = match (written, port) {
        (Some(true), _) => (true, "TLS, from the address".to_owned()),
        (Some(false), _) => (false, "No TLS, from the address".to_owned()),
        (None, Some(443)) => (true, "TLS, guessed from port 443".to_owned()),
        (None, Some(port)) => (false, format!("No TLS, guessed from port {port}")),
        (None, None) if is_local(&host) => (
            false,
            "No TLS, guessed because the host is on a private network".to_owned(),
        ),
        (None, None) => (
            true,
            "TLS, guessed because the address has no port".to_owned(),
        ),
    };
    let path = tail.split(['?', '#']).next().unwrap_or_default();
    Ok(Address {
        url: WireUrl {
            scheme: if tls { "https" } else { "http" }.to_owned(),
            username: None,
            password: None,
            host,
            port,
            path: path.trim_end_matches('/').to_owned(),
            query: None,
            fragment: None,
        },
        reading: Reading {
            tls,
            written: written.is_some(),
            reason,
        },
    })
}

fn split_port(authority: &str) -> Result<(&str, Option<u16>), String> {
    // IPv6 has `:` inside the square brackets, so the port is only searched after `]`.
    let after = authority.rfind(']').map_or(0, |at| at + 1);
    let Some(at) = authority[after..].rfind(':').map(|at| after + at) else {
        return Ok((authority, None));
    };
    let port = &authority[at + 1..];
    let port = port
        .parse()
        .map_err(|_| format!("the port {port} is not a number from 0 to 65535"))?;
    Ok((&authority[..at], Some(port)))
}

fn is_local(host: &str) -> bool {
    let name = host.to_ascii_lowercase();
    if name == "localhost" || name.ends_with(".localhost") {
        return true;
    }
    match name.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => is_local_v4(ip),
        Ok(IpAddr::V6(ip)) => is_local_v6(ip),
        Err(_) => false,
    }
}

fn is_local_v4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
}

fn is_local_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    let unique_local = first & 0xfe00 == 0xfc00;
    let link_local = first & 0xffc0 == 0xfe80;
    ip.is_loopback() || ip.is_unspecified() || unique_local || link_local
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_decides_tls_and_without_one_the_port_and_host_do() {
        let cases = [
            ("grpcs://localhost:50051", true),
            ("https://10.0.0.1", true),
            ("grpc://api.shop.com:443", false),
            ("http://api.shop.com", false),
            ("api.shop.com:443", true),
            ("api.shop.com", true),
            ("api.shop.com:50051", false),
            ("localhost", false),
            ("127.0.0.1:8080", false),
            ("192.168.1.9", false),
            ("[::1]:50051", false),
            ("[fd00::1]", false),
            ("[2001:db8::1]", true),
        ];
        for (text, tls) in cases {
            assert_eq!(read(text).unwrap().url.is_tls(), tls, "{text}");
        }
    }

    #[test]
    fn keeps_host_port_and_path_prefix() {
        let address = read("grpcs://Bücher.example:8443/api/").unwrap();
        assert_eq!(address.url.host, "xn--bcher-kva.example");
        assert_eq!(address.url.port, Some(8443));
        assert_eq!(address.url.path, "/api");
        assert_eq!(read("[::1]:9").unwrap().url.host, "::1");
    }

    #[test]
    fn refuses_what_cannot_be_called_without_repeating_a_password() {
        for text in ["ws://shop", "", "grpc://", "shop:abc", "me:hunter2@shop"] {
            let error = read(text).unwrap_err();
            assert!(!error.contains("hunter2"), "{error}");
        }
    }
}
