use openssl::hash::MessageDigest;
use s1post_core::{Auth, Body, Request, WireUrl};

use crate::{
    AuthError, SignContext,
    aws_signature::{ALGORITHM, Scope, names},
    crypto::{hash_body, hex},
    params::{filled, required},
    query::{append, remove, segments, strict},
    simple::set_authorization,
    time,
};

const S3_PRESIGN_SECONDS: &str = "86400";

/// Headers that proxies or HTTP libraries may change on the way, so they are left out of the signature.
const UNSIGNED: [&str; 6] = [
    "authorization",
    "connection",
    "expect",
    "range",
    "user-agent",
    "x-amzn-trace-id",
];

/// Parameters of an old signature already in the URL.
const OLD_SIGNATURE: [&str; 5] = [
    "X-Amz-Date",
    "X-Amz-Algorithm",
    "X-Amz-Credential",
    "X-Amz-SignedHeaders",
    "X-Amz-Signature",
];

/// AWS Signature Version 4, placed in headers or in the URL.
pub fn sign(
    auth: &Auth,
    request: &mut Request,
    context: &SignContext<'_>,
) -> Result<(), AuthError> {
    let access_key = required(auth, "accessKey", "AWS access key")?;
    let scope = Scope {
        secret_key: required(auth, "secretKey", "AWS secret key")?,
        date_time: time::compact(context.now),
        region: filled(auth, "region").unwrap_or("us-east-1".into()),
        service: filled(auth, "service").unwrap_or("execute-api".into()),
    };
    let token = filled(auth, "sessionToken");
    let credential = format!("{access_key}/{}", scope.path());

    // Sign a copy so that a failure midway does not leave a half-signed request.
    let mut signed = request.clone();
    signed.headers.remove("Authorization");
    signed.headers.remove("X-Amz-Date");
    if !signed.headers.contains("Host") {
        signed.headers.push("Host", signed.url.host_header());
    }
    if auth.flag("addAuthDataToQuery") {
        sign_url(&mut signed, &scope, &credential, token.as_deref())?;
    } else {
        sign_headers(&mut signed, &scope, &credential, token)?;
    }
    *request = signed;
    Ok(())
}

fn sign_headers(
    request: &mut Request,
    scope: &Scope,
    credential: &str,
    token: Option<String>,
) -> Result<(), AuthError> {
    remove(&mut request.url, |name| {
        is_old_signature(name) || name == b"X-Amz-Security-Token"
    });
    let payload = payload_hash(&request.body)?;
    request.headers.remove("X-Amz-Security-Token");
    request.headers.remove("X-Amz-Content-Sha256");
    if let Some(token) = token {
        request.headers.push("X-Amz-Security-Token", token);
    }
    if scope.is_s3() || !request.body.is_empty() {
        request
            .headers
            .push("X-Amz-Content-Sha256", payload.clone());
    }
    request.headers.push("X-Amz-Date", scope.date_time.clone());
    let headers = signed_headers(request);
    let names = names(&headers);
    let signature = scope.signature(request, &headers, &payload)?;
    set_authorization(
        request,
        format!(
            "{ALGORITHM} Credential={credential}, SignedHeaders={names}, Signature={signature}"
        ),
    );
    Ok(())
}

fn sign_url(
    request: &mut Request,
    scope: &Scope,
    credential: &str,
    token: Option<&str>,
) -> Result<(), AuthError> {
    let payload = if scope.is_s3() {
        "UNSIGNED-PAYLOAD".to_string()
    } else {
        payload_hash(&request.body)?
    };
    let headers = signed_headers(request);
    let url = &mut request.url;
    remove(url, |name| {
        is_old_signature(name) || token.is_some() && name == b"X-Amz-Security-Token"
    });
    let names = names(&headers);
    let expires = scope.is_s3() && !has_expiry(url);
    for (name, value) in [
        ("X-Amz-Security-Token", token),
        ("X-Amz-Expires", expires.then_some(S3_PRESIGN_SECONDS)),
        ("X-Amz-Date", Some(scope.date_time.as_str())),
        ("X-Amz-Algorithm", Some(ALGORITHM)),
        ("X-Amz-Credential", Some(credential)),
        ("X-Amz-SignedHeaders", Some(&names)),
    ] {
        if let Some(value) = value {
            append(url, &format!("{name}={}", strict(value)));
        }
    }
    let signature = scope.signature(request, &headers, &payload)?;
    append(&mut request.url, &format!("X-Amz-Signature={signature}"));
    Ok(())
}

fn is_old_signature(name: &[u8]) -> bool {
    OLD_SIGNATURE.iter().any(|old| old.as_bytes() == name)
}

fn has_expiry(url: &WireUrl) -> bool {
    segments(url.query.as_deref().unwrap_or("")).any(|(name, _)| name == "X-Amz-Expires")
}

fn payload_hash(body: &Body) -> Result<String, AuthError> {
    let hash = hash_body(MessageDigest::sha256(), body, None, b"", b"")?;
    Ok(hex(&hash))
}

/// Signed headers, sorted by name. Repeated names are merged into one line.
fn signed_headers(request: &Request) -> Vec<(String, String)> {
    let mut headers: Vec<(String, String)> = vec![];
    for header in &request.headers {
        let name = header.name.to_lowercase();
        if UNSIGNED.contains(&name.as_str()) {
            continue;
        }
        let value = header
            .value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        match headers.iter_mut().find(|(known, _)| *known == name) {
            Some((_, values)) => *values += &format!(",{value}"),
            None => headers.push((name, value)),
        }
    }
    headers.sort();
    headers
}
