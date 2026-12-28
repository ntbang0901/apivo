//! The headers of a call: the user's metadata, authentication, then what gRPC requires.

use std::time::{Duration, SystemTime};

use s1post_auth::{SignContext, Signer};
use s1post_core::{Auth, Body, Headers, Request, WireUrl};
use s1post_grpc::json::decode_base64;

const USER_AGENT: &str = concat!("s1post/", env!("CARGO_PKG_VERSION"), " grpc");

/// Names set by the app or HTTP/2, so user rows of the same name are not sent.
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
            notes.push(format!(
                "metadata {name} was not sent because the app sets this name"
            ));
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

/// The rows that can be sent. Used when asking for the method list: one mistyped row should only block the real
/// call, which is where its error is reported.
pub fn sendable(metadata: &[(String, String)]) -> Vec<(String, String)> {
    let mut rows = metadata.to_vec();
    rows.retain(|(name, value)| {
        let name = name.trim().to_ascii_lowercase();
        push(&mut Headers::new(), name, value).is_ok()
    });
    rows
}

/// The error message never repeats the value, because it may be a secret.
fn push(headers: &mut Headers, name: String, value: &str) -> Result<(), String> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c);
    if !name.chars().all(allowed) {
        return Err(format!(
            "the metadata name {name:?} may only contain unaccented letters, digits and - _ ."
        ));
    }
    if name.ends_with("-bin") {
        if decode_base64(value.trim()).is_none() {
            return Err(format!(
                "metadata {name} must be base64 because its name ends with -bin"
            ));
        }
    } else if !value.chars().all(|c| (' '..='~').contains(&c)) {
        return Err(format!(
            "metadata {name} has non-ASCII characters; rename it to {name}-bin and give the value in base64"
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
                "gRPC has no URL parameters, so the API key {name} is sent as metadata"
            ));
            headers.remove(&name);
            return push(headers, name, &value);
        }
        "apikey" | "basic" | "bearer" | "oauth2" | "jwt" | "asap" => {}
        other => {
            return Err(format!(
                "the {} auth type does not work with gRPC; pick another on the Authorization tab",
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
        .map_err(|error| format!("could not sign the call: {error}"))?;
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
    // Without random numbers from the system the signature is still valid, only the nonce repeats.
    let _ = getrandom::fill(&mut bytes);
    let letters = b"0123456789abcdefghijklmnopqrstuvwxyz";
    bytes
        .iter()
        .map(|byte| char::from(letters[usize::from(*byte) % letters.len()]))
        .collect()
}

/// `grpc-timeout` takes at most 8 digits.
fn timeout(limit: Duration) -> String {
    let millis = limit.as_millis();
    if millis <= 99_999_999 {
        format!("{millis}m")
    } else {
        format!("{}S", limit.as_secs().min(99_999_999))
    }
}
