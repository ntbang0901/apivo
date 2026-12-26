//! Header của một lời gọi: metadata của người dùng, xác thực, rồi phần gRPC đòi.

use std::time::{Duration, SystemTime};

use s1post_auth::{SignContext, Signer};
use s1post_core::{Auth, Body, Headers, Request, WireUrl};
use s1post_grpc::json::decode_base64;

const USER_AGENT: &str = concat!("s1post/", env!("CARGO_PKG_VERSION"), " grpc");

/// Tên do app hay HTTP/2 đặt, nên hàng cùng tên của người dùng không được gửi.
pub fn is_reserved(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with(':')
        || name.starts_with("grpc-")
        || matches!(
            name.as_str(),
            "content-type"
                | "te"
                | "host"
                | "connection"
                | "keep-alive"
                | "transfer-encoding"
                | "upgrade"
                | "proxy-connection"
        )
}

#[derive(Debug)]
pub struct Head {
    pub headers: Headers,
    pub notes: Vec<String>,
}

pub fn build(
    metadata: &[(String, String)],
    auth: Option<&Auth>,
    url: &WireUrl,
    deadline: Option<Duration>,
) -> Result<Head, String> {
    let mut headers = Headers::new();
    let mut notes = vec![];
    for (name, value) in metadata {
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        if is_reserved(&name) {
            notes.push(format!("không gửi metadata {name} vì tên này do app đặt"));
            continue;
        }
        push(&mut headers, name, value)?;
    }
    if let Some(auth) = auth {
        authorize(&mut headers, auth, url, &mut notes)?;
    }
    headers.push("content-type", "application/grpc");
    headers.push("te", "trailers");
    if !headers.contains("user-agent") {
        headers.push("user-agent", USER_AGENT);
    }
    headers.push("grpc-accept-encoding", "gzip, identity");
    if let Some(limit) = deadline {
        headers.push("grpc-timeout", timeout(limit));
    }
    Ok(Head { headers, notes })
}

/// Các hàng gửi được. Dùng khi hỏi danh sách method: một hàng gõ sai chỉ nên chặn lời gọi thật,
/// là nơi câu lỗi về nó được báo.
pub fn sendable(metadata: &[(String, String)]) -> Vec<(String, String)> {
    let mut rows = metadata.to_vec();
    rows.retain(|(name, value)| {
        let name = name.trim().to_ascii_lowercase();
        push(&mut Headers::new(), name, value).is_ok()
    });
    rows
}

/// Câu lỗi không bao giờ nhắc lại giá trị, vì nó có thể là bí mật.
fn push(headers: &mut Headers, name: String, value: &str) -> Result<(), String> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c);
    if !name.chars().all(allowed) {
        return Err(format!(
            "tên metadata {name:?} chỉ được gồm chữ không dấu, số và - _ ."
        ));
    }
    if name.ends_with("-bin") {
        if decode_base64(value.trim()).is_none() {
            return Err(format!(
                "metadata {name} phải là base64 vì tên kết thúc bằng -bin"
            ));
        }
    } else if !value.chars().all(|c| (' '..='~').contains(&c)) {
        return Err(format!(
            "metadata {name} có chữ ngoài ASCII; đổi tên thành {name}-bin và đưa giá trị dạng base64"
        ));
    }
    headers.push(name, value.trim());
    Ok(())
}

fn authorize(
    headers: &mut Headers,
    auth: &Auth,
    url: &WireUrl,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    match auth.kind.as_str() {
        "" | "noauth" => return Ok(()),
        "apikey" if auth.text("in").as_deref() == Some("query") => {
            let name = auth.text("key").unwrap_or_default().to_ascii_lowercase();
            let value = auth.text("value").unwrap_or_default();
            notes.push(format!(
                "gRPC không có tham số URL nên API key {name} được gửi trong metadata"
            ));
            headers.remove(&name);
            return push(headers, name, &value);
        }
        "apikey" | "basic" | "bearer" | "oauth2" | "jwt" | "asap" => {}
        other => {
            return Err(format!(
                "kiểu {} không dùng được với gRPC, chọn kiểu khác ở mục Xác thực",
                title(other)
            ));
        }
    }
    let mut request = Request {
        method: "POST".into(),
        url: url.clone(),
        headers: Headers::new(),
        body: Body::empty(),
    };
    let context = SignContext {
        now: SystemTime::now(),
        nonce: &random,
    };
    Signer::new(auth)
        .and_then(|mut signer| signer.sign(&mut request, &context))
        .map_err(|error| format!("không ký được lời gọi: {error}"))?;
    for header in request.headers.iter() {
        let name = header.name.to_ascii_lowercase();
        headers.remove(&name);
        push(headers, name, &header.value)?;
    }
    Ok(())
}

fn title(kind: &str) -> &str {
    match kind {
        "digest" => "Digest",
        "ntlm" => "NTLM",
        "awsv4" => "AWS Signature",
        "hawk" => "Hawk",
        "oauth1" => "OAuth 1.0",
        "edgegrid" => "Akamai EdgeGrid",
        other => other,
    }
}

fn random(length: usize) -> String {
    let mut bytes = vec![0; length];
    // Máy không cho số ngẫu nhiên thì chữ ký vẫn đúng, chỉ là nonce lặp lại.
    let _ = getrandom::fill(&mut bytes);
    let letters = b"0123456789abcdefghijklmnopqrstuvwxyz";
    bytes
        .iter()
        .map(|byte| char::from(letters[usize::from(*byte) % letters.len()]))
        .collect()
}

/// `grpc-timeout` nhận nhiều nhất 8 chữ số.
fn timeout(limit: Duration) -> String {
    let millis = limit.as_millis();
    if millis <= 99_999_999 {
        format!("{millis}m")
    } else {
        format!("{}S", limit.as_secs().min(99_999_999))
    }
}
