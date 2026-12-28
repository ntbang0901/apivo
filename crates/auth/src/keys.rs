use openssl::pkey::{PKey, Private};

use crate::{AuthError, crypto::base64_lenient, query::decode};

/// Reads a private key: PEM (PKCS#8, PKCS#1, SEC1), base64 DER, or the `data:` URI of ASAP.
///
/// PEM is split here instead of by OpenSSL, because keys pasted into a field or stored in a variable often
/// lose their line breaks, or turn them into the two characters `\n`.
pub fn load(text: &str) -> Result<PKey<Private>, AuthError> {
    let text = text.replace("\\r", "").replace("\\n", "\n");
    let encoded = if let Some((_, data)) = data_uri(&text) {
        data
    } else if text.contains("-----BEGIN") {
        pem_body(&text)?
    } else {
        &text
    };
    PKey::private_key_from_der(&base64_lenient(encoded)).map_err(|_| broken())
}

/// The key name in `data:application/pkcs8;kid=...;base64,`, and the data.
fn data_uri(text: &str) -> Option<(Option<String>, &str)> {
    let (head, data) = text.trim().strip_prefix("data:")?.split_once(',')?;
    let kid = head
        .split(';')
        .find_map(|field| field.trim().strip_prefix("kid="))
        .map(|kid| String::from_utf8_lossy(&decode(kid, false)).into_owned());
    Some((kid, data))
}

/// A `data:` key carries its name, which must match the `kid` that will be sent.
pub fn check_kid(text: &str, kid: &str) -> Result<(), AuthError> {
    match data_uri(text) {
        Some((Some(own), _)) if own != kid => Err(AuthError::Invalid(
            "the kid entered differs from the kid in the private key".into(),
        )),
        _ => Ok(()),
    }
}

fn pem_body(text: &str) -> Result<&str, AuthError> {
    let mut found_other = false;
    for block in text.split("-----BEGIN ").skip(1) {
        let Some((label, rest)) = block.split_once("-----") else {
            continue;
        };
        let body = rest.split("-----END").next().unwrap_or(rest);
        if label.starts_with("ENCRYPTED") || body.contains("ENCRYPTED") {
            return Err(AuthError::Invalid(
                "the private key has a passphrase, which is not supported; use a key without one"
                    .into(),
            ));
        }
        if label.ends_with("PRIVATE KEY") {
            return Ok(body);
        }
        found_other = true;
    }
    Err(if found_other {
        AuthError::Invalid("this is a public key or certificate; a private key is needed".into())
    } else {
        broken()
    })
}

fn broken() -> AuthError {
    AuthError::Invalid("could not read the private key; a PKCS#8 PEM is expected".into())
}
