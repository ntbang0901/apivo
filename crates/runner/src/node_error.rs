//! Lỗi mạng đưa cho script, viết như Node: script cũ so `code`, `syscall` hay tìm chữ trong câu lỗi.

use s1post_http::{HttpError, SendError};
use s1post_model::RequestDef;
use s1post_script::HostError;
use serde_json::{Map, Value, json};

/// Số hiệu của libuv cho lỗi không tìm thấy tên miền; hệ điều hành không có số này.
const UV_EAI_NONAME: i64 = -3008;

pub(crate) fn from_send(error: &SendError) -> HostError {
    let code = error.error.code();
    match &error.error {
        HttpError::Dns { host, .. } => not_found(host),
        HttpError::Connect { address, source } => {
            let (host, port) = split_port(address);
            let shown = match port {
                Some(port) => format!("connect {code} {host}:{port}"),
                None => format!("connect {code} {host}"),
            };
            let mut fields = system("connect", source.raw_os_error());
            fields.insert("address".into(), json!(host));
            if let Some(port) = port {
                fields.insert("port".into(), json!(port));
            }
            make(code, shown, fields)
        }
        HttpError::Io(source) => {
            let fields = system("read", source.raw_os_error());
            make(code, format!("read {code}"), fields)
        }
        HttpError::Closed => make(code, "socket hang up", Map::new()),
        HttpError::Stopped => make(code, "aborted", Map::new()),
        HttpError::Timeout { .. } => make(code, code, Map::new()),
        HttpError::Protocol(reason) => make(code, format!("Parse Error: {reason}"), Map::new()),
        HttpError::Tls { reason, .. } => {
            let text = certificate(code).map_or_else(
                || format!("write {code}: {reason}"),
                std::borrow::ToOwned::to_owned,
            );
            make(code, text, Map::new())
        }
        HttpError::TooManyRedirects { .. } => {
            let text = "Exceeded maxRedirects. Probably stuck in a redirect loop";
            let last = error.hops.last().map(|hop| hop.request.url.to_string());
            make(
                code,
                format!("{text} {}", last.unwrap_or_default()),
                Map::new(),
            )
        }
        // Node không có câu nào tương ứng, hoặc câu của nó nói ít hơn.
        other => make(code, other.to_string(), Map::new()),
    }
}

/// URL không gửi được. Postman vẫn gửi và nhận lại lỗi của Node, nên script chờ thấy lỗi đó.
pub(crate) fn from_url(def: &RequestDef) -> Option<HostError> {
    let host = def.url.host.as_deref().unwrap_or_default();
    if host.contains("{{") {
        return Some(not_found(host));
    }
    let port = def.url.port.as_deref()?;
    port.parse::<u16>().is_err().then(|| {
        let text = format!("Port should be >= 0 and < 65536. Received type string ('{port}').");
        let fields = Map::from_iter([("name".to_owned(), json!("RangeError"))]);
        make("ERR_SOCKET_BAD_PORT", text, fields)
    })
}

fn not_found(host: &str) -> HostError {
    let mut fields = system("getaddrinfo", None);
    fields.insert("errno".into(), json!(UV_EAI_NONAME));
    fields.insert("hostname".into(), json!(host));
    make("ENOTFOUND", format!("getaddrinfo ENOTFOUND {host}"), fields)
}

fn system(call: &str, number: Option<i32>) -> Map<String, Value> {
    let mut fields = Map::new();
    if let Some(number) = number {
        fields.insert("errno".into(), json!(-number));
    }
    fields.insert("syscall".into(), json!(call));
    fields
}

fn make(code: &str, message: impl Into<String>, fields: Map<String, Value>) -> HostError {
    HostError {
        code: Some(code.to_owned()),
        message: message.into(),
        fields,
    }
}

/// `127.0.0.1:80` và `[::1]:80`. Địa chỉ của proxy có thể không kèm cổng.
fn split_port(address: &str) -> (&str, Option<u16>) {
    let split = address
        .rsplit_once(':')
        .and_then(|(host, port)| Some((host, port.parse().ok()?)));
    match split {
        Some((host, port)) => (host.trim_matches(['[', ']']), Some(port)),
        None => (address, None),
    }
}

fn certificate(code: &str) -> Option<&'static str> {
    Some(match code {
        "CERT_HAS_EXPIRED" => "certificate has expired",
        "CERT_NOT_YET_VALID" => "certificate is not yet valid",
        "DEPTH_ZERO_SELF_SIGNED_CERT" => "self-signed certificate",
        "SELF_SIGNED_CERT_IN_CHAIN" => "self-signed certificate in certificate chain",
        "UNABLE_TO_GET_ISSUER_CERT_LOCALLY" => "unable to get local issuer certificate",
        "UNABLE_TO_VERIFY_LEAF_SIGNATURE" => "unable to verify the first certificate",
        "ERR_TLS_CERT_ALTNAME_INVALID" => "Hostname/IP does not match certificate's altnames",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(error: HttpError) -> HostError {
        from_send(&SendError {
            error,
            hops: vec![],
        })
    }

    #[test]
    fn connection_errors_name_the_address_like_node() {
        let refused = |address: &str| HttpError::Connect {
            address: address.into(),
            source: std::io::Error::from_raw_os_error(if cfg!(target_os = "macos") {
                61
            } else {
                111
            }),
        };
        let error = seen(refused("[::1]:80"));
        assert_eq!(error.message, "connect ECONNREFUSED ::1:80");
        let fields = &error.fields;
        assert_eq!(fields["address"], "::1");
        assert_eq!(fields["port"], 80);
        assert!(fields["errno"].as_i64().unwrap() < 0);
        assert_eq!(
            seen(refused("proxy.vn")).message,
            "connect ECONNREFUSED proxy.vn"
        );
    }

    #[test]
    fn a_server_that_hangs_up_is_a_socket_hang_up() {
        let error = seen(HttpError::Closed);
        assert_eq!(
            (error.message.as_str(), error.code.as_deref()),
            ("socket hang up", Some("ECONNRESET"))
        );
    }

    #[test]
    fn a_bad_certificate_uses_the_words_of_openssl() {
        let error = seen(HttpError::Tls {
            host: "h.vn".into(),
            reason: "chứng chỉ đã hết hạn (CERT_HAS_EXPIRED)".into(),
        });
        assert_eq!(error.message, "certificate has expired");
    }
}
