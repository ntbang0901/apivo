use openssl::hash::MessageDigest;
use s1post_core::{Auth, Request, value_to_text};
use serde_json::Value;

use crate::{
    AuthError, SignContext,
    crypto::{base64, hash_body, hmac, uuid},
    params::{filled, required},
    simple::set_authorization,
    time,
};

const DEFAULT_MAX_BODY: u64 = 131_072;

/// Akamai EdgeGrid, theo https://techdocs.akamai.com/developer/docs/edgegrid
pub fn sign(
    auth: &Auth,
    request: &mut Request,
    context: &SignContext<'_>,
) -> Result<(), AuthError> {
    let access_token = required(auth, "accessToken", "EdgeGrid access token")?;
    let client_token = required(auth, "clientToken", "EdgeGrid client token")?;
    let secret = required(auth, "clientSecret", "EdgeGrid client secret")?;
    let timestamp = filled(auth, "timestamp").unwrap_or_else(|| time::with_colons(context.now));
    let nonce = match filled(auth, "nonce") {
        Some(nonce) => nonce,
        None => uuid(context)?,
    };
    let method = request.method.to_uppercase();

    // Akamai only signs the body of a POST.
    let content = if method == "POST" && !request.body.is_empty() {
        let limit = filled(auth, "maxBodySize").and_then(|text| text.trim().parse().ok());
        let limit = Some(limit.unwrap_or(DEFAULT_MAX_BODY));
        base64(hash_body(
            MessageDigest::sha256(),
            &request.body,
            limit,
            b"",
            b"",
        )?)
    } else {
        String::new()
    };
    let header = format!(
        "EG1-HMAC-SHA256 client_token={client_token};access_token={access_token};\
         timestamp={timestamp};nonce={nonce};"
    );
    let data = [
        method,
        request.url.scheme.clone(),
        signed_host(auth, request),
        request.url.target(),
        signed_headers(auth, request),
        content,
        header.clone(),
    ]
    .join("\t");
    let sha256 = MessageDigest::sha256();
    let key = base64(hmac(sha256, secret.as_bytes(), timestamp.as_bytes())?);
    let signature = base64(hmac(sha256, key.as_bytes(), data.as_bytes())?);
    set_authorization(request, format!("{header}signature={signature}"));
    Ok(())
}

/// The host used for signing. `baseURL` replaces the request host when going through a proxy.
fn signed_host(auth: &Auth, request: &Request) -> String {
    let Some(base) = filled(auth, "baseURL") else {
        return request.url.host_header();
    };
    let rest = base
        .split_once("://")
        .map_or(base.as_str(), |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.to_lowercase()
}

/// The chosen headers, in the order the user listed them, runs of whitespace collapsed, empty ones dropped.
fn signed_headers(auth: &Auth, request: &Request) -> String {
    let names = match auth.params.get("headersToSign") {
        Some(Value::Array(names)) => {
            let names: Vec<String> = names.iter().map(value_to_text).collect();
            names.join(",")
        }
        Some(value) => value_to_text(value),
        None => String::new(),
    };
    names
        .split(',')
        .filter_map(|name| {
            let name = name.trim();
            let value = request.headers.get(name)?;
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            (!value.is_empty()).then(|| format!("{}:{value}", name.to_lowercase()))
        })
        .collect::<Vec<_>>()
        .join("\t")
}
