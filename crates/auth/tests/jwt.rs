#[allow(dead_code)]
mod common;

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use common::{
    keys::{pem, private, verifies},
    *,
};
use s1post_core::Request;
use serde_json::{Value, json};

fn try_sign(kind: &str, params: Value) -> Result<Request, String> {
    let mut request = request("GET", "https://a/?x=1");
    match sign(&auth(kind, params), &mut request, 1_700_000_000, "n0nce") {
        Ok(()) => Ok(request),
        Err(error) => Err(error.to_string()),
    }
}

fn token(request: &Request) -> &str {
    authorization(request).strip_prefix("Bearer ").unwrap()
}

fn decode(part: &str) -> Vec<u8> {
    BASE64_URL_SAFE_NO_PAD.decode(part).unwrap()
}

/// Header, payload, the signed part and the signature.
fn split(token: &str) -> (Value, Value, &str, Vec<u8>) {
    let (input, signature) = token.rsplit_once('.').unwrap();
    let (header, payload) = input.split_once('.').unwrap();
    let json = |part| serde_json::from_slice(&decode(part)).unwrap();
    (json(header), json(payload), input, decode(signature))
}

/// A base64 field full of odd characters decodes to an empty key. It is still signed with that empty key.
#[test]
fn secret_that_decodes_to_nothing_still_signs() {
    let params = json!({
        "algorithm": "HS256", "secret": "!!!", "isSecretBase64Encoded": true, "payload": "{}",
    });
    assert_eq!(
        try_sign("jwt", params).as_ref().map(token),
        Ok("eyJhbGciOiJIUzI1NiJ9.e30.4E_Bsx-pJi3kOW9wVXN8CgbATwP09D9V5gxh9-9zSZ0")
    );
}

#[test]
fn rsa_pss_signatures_verify() {
    for algorithm in ["PS256", "PS384", "PS512"] {
        let params =
            json!({"algorithm": algorithm, "privateKey": pem("rsa-pkcs8"), "payload": {"a": 1}});
        let request = try_sign("jwt", params).unwrap();
        let (header, _, input, signature) = split(token(&request));
        assert_eq!(header["alg"], algorithm);
        assert!(
            verifies(algorithm, &private("rsa"), input, &signature),
            "{algorithm}"
        );
    }
}

#[test]
fn ecdsa_signatures_have_fixed_length_and_verify() {
    for (algorithm, name, size) in [
        ("ES256", "ec256", 32),
        ("ES384", "ec384", 48),
        ("ES512", "ec521", 66),
    ] {
        let key = private(name);
        // r or s starts with a zero byte in about 1 in 128 signatures, so sign many times to hit it.
        for _ in 0..300 {
            let params = json!({"algorithm": algorithm, "privateKey": pem(name), "payload": {}});
            let request = try_sign("jwt", params).unwrap();
            let (_, _, input, signature) = split(token(&request));
            assert_eq!(signature.len(), size * 2, "{algorithm}");
            assert!(verifies(algorithm, &key, input, &signature), "{algorithm}");
        }
    }
}

/// Keys often lose their line breaks when pasted into a field or stored in an environment variable.
#[test]
fn accepts_private_keys_in_common_shapes() {
    let sign_with = |key: String| {
        let params = json!({"algorithm": "RS256", "privateKey": key, "payload": {"a": 1}});
        token(&try_sign("jwt", params).unwrap()).to_string()
    };
    let whole = pem("rsa-pkcs8");
    let expected = sign_with(whole.clone());
    for variant in [
        pem("rsa-pkcs1"),
        whole.replace('\n', "\r\n"),
        whole.replace('\n', "\\n"),
        whole.replace('\n', " "),
        whole.replace('\n', ""),
        format!("  \n{whole}\n  "),
        whole
            .lines()
            .filter(|line| !line.starts_with('-'))
            .collect(),
    ] {
        assert_eq!(sign_with(variant.clone()), expected, "{}", &variant[..40]);
    }
    let sec1 = json!({"algorithm": "ES256", "privateKey": pem("ec256-sec1"), "payload": {}});
    assert!(try_sign("jwt", sec1).is_ok());
}

#[test]
fn explains_wrong_keys_without_showing_them() {
    for (algorithm, key, expected) in [
        ("RS256", pem("ec256"), "RS256 needs a private RSA key"),
        (
            "ES256",
            pem("rsa-pkcs8"),
            "ES256 needs a private EC P-256 curve key",
        ),
        (
            "ES256",
            pem("ec384"),
            "ES256 needs a private EC P-256 curve key",
        ),
        ("RS256", pem("rsa-public"), "a private key is needed"),
        ("RS256", pem("rsa-encrypted"), "has a passphrase"),
        ("RS256", "c2VjcmV0LWtleQ".into(), "could not read"),
        ("RS256", String::new(), "missing JWT private key"),
        ("HS255", "x".into(), "HS255"),
    ] {
        let error =
            try_sign("jwt", json!({"algorithm": algorithm, "privateKey": key})).unwrap_err();
        assert!(error.contains(expected), "{algorithm}: {error}");
        assert!(key.is_empty() || !error.contains(&key), "{error}");
    }
}

#[test]
fn bad_json_is_reported_with_its_place() {
    let params = |payload: &str| json!({"algorithm": "HS256", "secret": "s", "payload": payload});
    let error = try_sign("jwt", params("{\"password\": hunter2}")).unwrap_err();
    assert!(
        error.contains("JWT payload") && error.contains("column"),
        "{error}"
    );
    assert!(!error.contains("hunter2"));
    assert!(
        try_sign("jwt", params("[1]"))
            .unwrap_err()
            .contains("object")
    );
}

#[test]
fn payload_keeps_order_and_number_forms_of_javascript() {
    let params = json!({
        "algorithm": "HS256", "secret": "s",
        "payload": r#"{"z": 1.0, "a": 12345678901234567890, "7": true}"#,
    });
    let request = try_sign("jwt", params).unwrap();
    let payload = token(&request).split('.').nth(1).unwrap();
    assert_eq!(
        decode(payload),
        br#"{"7":true,"z":1,"a":12345678901234567000}"#
    );
}

/// The ASAP specification: https://s2sauth.bitbucket.io/spec/
#[test]
fn asap_token_carries_the_required_claims() {
    let params = json!({
        "iss": "micros/a", "aud": ["b", "c"], "kid": "micros/a/key1", "exp": "60",
        "privateKey": pem("rsa-pkcs8"),
    });
    let request = try_sign("asap", params).unwrap();
    let (header, payload, input, signature) = split(token(&request));
    assert_eq!(header, json!({"alg": "RS256", "kid": "micros/a/key1"}));
    let jti = payload["jti"].as_str().unwrap().to_string();
    assert_eq!(jti.len(), 36);
    assert_eq!(
        payload,
        json!({"iat": 1_700_000_000, "iss": "micros/a", "sub": "micros/a", "jti": jti,
            "aud": ["b", "c"], "exp": 1_700_000_060})
    );
    assert!(verifies("RS256", &private("rsa"), input, &signature));
}

#[test]
fn asap_accepts_data_uri_keys_only_with_their_own_kid() {
    let der = private("rsa").private_key_to_pkcs8().unwrap();
    let uri = format!(
        "data:application/pkcs8;kid=micros%2Fkey;base64,{}",
        base64_text(&der)
    );
    let params = |kid: &str| json!({"iss": "a", "aud": "b", "kid": kid, "privateKey": uri});
    assert!(try_sign("asap", params("micros/key")).is_ok());
    let error = try_sign("asap", params("other")).unwrap_err();
    assert!(error.contains("kid"), "{error}");
}
