use s1post_core::{Auth, Request};
use serde_json::Value;

use crate::{
    AuthError, SignContext,
    crypto::base64,
    params::{filled, required},
    query,
};

/// Drops the header the user set and adds it at the end.
pub fn set_authorization(request: &mut Request, value: String) {
    request.headers.remove("Authorization");
    request.headers.push("Authorization", value);
}

pub fn basic(auth: &Auth, request: &mut Request, _: &SignContext<'_>) -> Result<(), AuthError> {
    let username = filled(auth, "username").unwrap_or_default();
    let password = filled(auth, "password").unwrap_or_default();
    let pair = base64(format!("{username}:{password}"));
    set_authorization(request, format!("Basic {pair}"));
    Ok(())
}

pub fn bearer(auth: &Auth, request: &mut Request, _: &SignContext<'_>) -> Result<(), AuthError> {
    let token = required(auth, "token", "token")?;
    set_authorization(request, format!("Bearer {token}"));
    Ok(())
}

pub fn apikey(auth: &Auth, request: &mut Request, _: &SignContext<'_>) -> Result<(), AuthError> {
    if auth.text("in").as_deref() == Some("query") {
        let key = auth.text("key").unwrap_or_default();
        query::replace(&mut request.url, &key, auth.text("value").as_deref());
        return Ok(());
    }
    let key = required(auth, "key", "API key name")?;
    let value = match auth.params.get("value") {
        // This exact text is sent when the value is null.
        Some(Value::Null) => "null".to_string(),
        _ => auth.text("value").unwrap_or_default(),
    };
    request.headers.remove(&key);
    request.headers.push(key, value);
    Ok(())
}

/// Only attaches an existing token. Getting and refreshing tokens is done elsewhere.
pub fn oauth2(auth: &Auth, request: &mut Request, _: &SignContext<'_>) -> Result<(), AuthError> {
    let token = required(auth, "accessToken", "access token")?;
    if filled(auth, "tokenType").is_some_and(|kind| kind.eq_ignore_ascii_case("mac")) {
        return Err(AuthError::Unsupported("oauth2 with a MAC token".into()));
    }
    match filled(auth, "addTokenTo").as_deref() {
        None | Some("header") => {
            let prefix = auth.text("headerPrefix").unwrap_or("Bearer".into());
            let value = match prefix.trim() {
                "" => token,
                prefix => format!("{prefix} {token}"),
            };
            set_authorization(request, value);
        }
        Some("queryParams") => {
            request.headers.remove("Authorization");
            query::replace(&mut request.url, "access_token", Some(&token));
        }
        Some(_) => return Err(unknown_place()),
    }
    Ok(())
}

pub fn unknown_place() -> AuthError {
    AuthError::Invalid("the place to put the token (addTokenTo) is not valid".into())
}
