//! Authentication turned into call metadata.

use s1post_core::Auth;
use s1post_grpc_call::{Head, build_head};
use s1post_model::{Encoding, UrlDef};
use serde_json::{Value, json};

fn head(kind: &str, params: Value) -> Result<Head, String> {
    let mut auth = Auth::new(kind);
    auth.params = params.as_object().unwrap().clone();
    let url = UrlDef::parse("https://api.shop.test/a.B/C").to_wire(Encoding::Standard);
    build_head(&[], Some(&auth), &url.unwrap(), None)
}

#[test]
fn every_supported_auth_becomes_metadata() {
    let key = json!({ "key": "X-Key", "value": "v", "in": "header" });
    let cases = [
        (
            "basic",
            json!({ "username": "u", "password": "p" }),
            "authorization",
            "Basic dTpw",
        ),
        (
            "bearer",
            json!({ "token": "t" }),
            "authorization",
            "Bearer t",
        ),
        (
            "oauth2",
            json!({ "accessToken": "t" }),
            "authorization",
            "Bearer t",
        ),
        ("apikey", key, "x-key", "v"),
    ];
    for (kind, params, name, value) in cases {
        let head = head(kind, params).unwrap();
        assert_eq!(head.headers.get(name), Some(value), "{kind}");
    }

    let signing = json!({ "algorithm": "HS256", "secret": "k", "payload": "{}" });
    let jwt = head("jwt", signing).unwrap();
    let sent = jwt.headers.get("authorization").unwrap();
    assert!(sent.starts_with("Bearer ey"), "{sent}");
}

#[test]
fn api_key_for_the_url_goes_as_metadata_and_says_so() {
    let head = head(
        "apikey",
        json!({ "key": "X-Key", "value": "v", "in": "query" }),
    )
    .unwrap();
    assert_eq!(head.headers.get("x-key"), Some("v"));
    assert!(
        head.notes[0].contains("no URL parameters"),
        "{:?}",
        head.notes
    );
}

#[test]
fn auth_that_signs_an_http_request_is_refused() {
    let error = head("digest", json!({})).unwrap_err();
    assert!(error.contains("does not work with gRPC"), "{error}");
}
