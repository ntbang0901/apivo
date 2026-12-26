//! Đọc địa chỉ gRPC người dùng gõ: có scheme thì theo scheme, không thì đoán TLS theo cổng và máy.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use s1post_core::WireUrl;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug)]
pub struct Address {
    /// Scheme là `https` khi dùng TLS, `http` khi không. `path` là phần đứng trước tên service.
    pub url: WireUrl,
    pub reading: Reading,
}

/// App hiểu địa chỉ ra sao, để hiện ở nút khóa cạnh ô địa chỉ.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcReading")]
pub struct Reading {
    pub tls: bool,
    /// Địa chỉ ghi scheme, không phải đoán.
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
            return Err("địa chỉ gRPC dùng grpcs://, grpc://, https:// hoặc http://".into());
        }
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if authority.contains('@') {
        return Err("địa chỉ gRPC không nhận tên và mật khẩu, đặt chúng ở mục Xác thực".into());
    }
    if authority.is_empty() {
        return Err("chưa nhập địa chỉ server".into());
    }
    let (host, port) = split_port(authority)?;
    let parsed = url::Url::parse(&format!("http://{host}/"))
        .map_err(|_| format!("không đọc được tên máy {host}"))?;
    let host = parsed.host_str().unwrap_or_default();
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let (tls, reason) = match (written, port) {
        (Some(true), _) => (true, "TLS, theo địa chỉ".to_owned()),
        (Some(false), _) => (false, "Không TLS, theo địa chỉ".to_owned()),
        (None, Some(443)) => (true, "TLS, đoán theo cổng 443".to_owned()),
        (None, Some(port)) => (false, format!("Không TLS, đoán theo cổng {port}")),
        (None, None) if is_local(&host) => (
            false,
            "Không TLS, đoán vì là máy trong mạng riêng".to_owned(),
        ),
        (None, None) => (true, "TLS, đoán vì địa chỉ không ghi cổng".to_owned()),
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
    // IPv6 có dấu `:` bên trong ngoặc vuông nên chỉ tìm cổng sau dấu `]`.
    let after = authority.rfind(']').map_or(0, |at| at + 1);
    let Some(at) = authority[after..].rfind(':').map(|at| after + at) else {
        return Ok((authority, None));
    };
    let port = &authority[at + 1..];
    let port = port
        .parse()
        .map_err(|_| format!("cổng {port} không phải số từ 0 tới 65535"))?;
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
