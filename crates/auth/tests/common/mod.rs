pub mod keys;

use std::time::{Duration, SystemTime};

use base64::{Engine, prelude::BASE64_STANDARD};
use s1post_auth::SignContext;
use s1post_core::{Auth, Body, Headers, HttpVersion, Request, Response, WireUrl};
use serde_json::Value;

pub fn request(method: &str, url: &str) -> Request {
    let (scheme, rest) = url.split_once("://").unwrap();
    let at = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, target) = rest.split_at(at);
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.ends_with(']') => (host, Some(port.parse().unwrap())),
        _ => (authority, None),
    };
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, Some(query.to_string())),
        None => (target, None),
    };
    Request {
        method: method.into(),
        url: WireUrl {
            scheme: scheme.into(),
            username: None,
            password: None,
            host: host.trim_matches(['[', ']']).into(),
            port,
            path: if path.is_empty() { "/" } else { path }.into(),
            query,
            fragment: None,
        },
        headers: Headers::new(),
        body: Body::empty(),
    }
}

pub fn response(status: u16, headers: &[(&str, &str)]) -> Response {
    Response {
        status,
        reason: String::new(),
        version: HttpVersion::Http11,
        headers: headers.iter().copied().collect(),
        trailers: Headers::new(),
        body: Default::default(),
        header_bytes: 0,
        body_bytes: 0,
        decode_error: None,
    }
}

pub fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

pub fn auth(kind: &str, params: Value) -> Auth {
    Auth {
        kind: kind.into(),
        params: params.as_object().unwrap().clone(),
    }
}

/// Ký một lần với thời gian và nonce cố định.
pub fn sign(
    auth: &Auth,
    request: &mut Request,
    seconds: u64,
    nonce: &str,
) -> Result<(), s1post_auth::AuthError> {
    s1post_auth::Signer::new(auth)?.sign(
        request,
        &SignContext {
            now: at(seconds),
            nonce: &|_| nonce.to_string(),
        },
    )
}

pub fn unbase64(text: &str) -> Vec<u8> {
    BASE64_STANDARD.decode(text).unwrap()
}

pub fn base64_text(bytes: &[u8]) -> String {
    BASE64_STANDARD.encode(bytes)
}

pub fn authorization(request: &Request) -> &str {
    request.headers.get("Authorization").unwrap_or("")
}
