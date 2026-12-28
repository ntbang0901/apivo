use s1post_core::{Auth, Request};
use serde_json::{Map, Value};

use crate::{
    AuthError, SignContext,
    crypto::uuid,
    jwt::{Algorithm, Family, encode_with_key},
    keys,
    params::{filled, object, required},
    simple::set_authorization,
    time::seconds,
};

const DEFAULT_LIFETIME: i64 = 3600;

/// Atlassian ASAP: a JWT signed with a private key, claims taken from the input fields and from `claims`.
pub fn sign(
    auth: &Auth,
    request: &mut Request,
    context: &SignContext<'_>,
) -> Result<(), AuthError> {
    let algorithm = Algorithm::find(&filled(auth, "alg").unwrap_or("RS256".into()))?;
    if algorithm.family == Family::Hmac {
        return Err(AuthError::Invalid(
            "ASAP only accepts RS, PS or ES algorithms".into(),
        ));
    }
    let kid = required(auth, "kid", "key ID (kid)")?;
    let private_key = required(auth, "privateKey", "ASAP private key")?;
    let mut claims = object(auth, "claims", "ASAP claims")?;

    let now = seconds(context.now) as i64;
    add(&mut claims, "iat", || Ok(now.into()))?;
    add(&mut claims, "iss", || field(auth, "iss", "issuer (iss)"))?;
    let issuer = claims["iss"].clone();
    add(&mut claims, "sub", || {
        Ok(field(auth, "sub", "subject").unwrap_or(issuer))
    })?;
    add(&mut claims, "jti", || Ok(uuid(context)?.into()))?;
    add(&mut claims, "aud", || field(auth, "aud", "audience (aud)"))?;
    add(&mut claims, "exp", || {
        let lifetime = filled(auth, "exp").and_then(|text| leading_integer(&text));
        Ok((now + lifetime.unwrap_or(DEFAULT_LIFETIME)).into())
    })?;

    keys::check_kid(&private_key, &kid)?;
    let header = Map::from_iter([
        ("alg".to_string(), Value::Null),
        ("kid".to_string(), auth.params["kid"].clone()),
    ]);
    let token = encode_with_key(algorithm, header, &claims, &keys::load(&private_key)?)?;
    set_authorization(request, format!("Bearer {token}"));
    Ok(())
}

/// A claim already in `claims` wins over the input field.
fn add(
    claims: &mut Map<String, Value>,
    name: &str,
    value: impl FnOnce() -> Result<Value, AuthError>,
) -> Result<(), AuthError> {
    if !claims.contains_key(name) {
        claims.insert(name.into(), value()?);
    }
    Ok(())
}

/// Keeps the type the user set: `aud` may be a list.
fn field(auth: &Auth, key: &str, name: &'static str) -> Result<Value, AuthError> {
    required(auth, key, name)?;
    Ok(auth.params[key].clone())
}

/// Reads the number at the start of a string like `parseInt`. `0` counts as not set.
fn leading_integer(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = digits
        .find(|letter: char| !letter.is_ascii_digit())
        .unwrap_or(digits.len());
    let number: i64 = digits[..end].parse().ok()?;
    let number = if text.starts_with('-') {
        -number
    } else {
        number
    };
    (number != 0 && number.abs() < i64::from(u32::MAX) * 1000).then_some(number)
}
