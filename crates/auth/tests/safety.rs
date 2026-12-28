//! No secret leaks, and a failed signature leaves the request intact.

#[allow(dead_code)]
mod common;

use common::*;
use s1post_auth::{AuthError, SignContext, Signer, Verdict};
use s1post_core::Body;
use serde_json::{Value, json};

const SECRET: &str = "S3CRET-value";

#[test]
fn debug_and_errors_never_show_secrets() {
    for (kind, params) in [
        ("basic", json!({"username": "u", "password": SECRET})),
        ("bearer", json!({"token": SECRET})),
        ("apikey", json!({"value": SECRET})),
        ("oauth2", json!({"accessToken": SECRET, "tokenType": "mac"})),
        (
            "oauth2",
            json!({"accessToken": SECRET, "addTokenTo": "nowhere"}),
        ),
        ("jwt", json!({"algorithm": "RS256", "privateKey": SECRET})),
        (
            "jwt",
            json!({"algorithm": "HS256", "secret": SECRET, "payload": SECRET}),
        ),
        (
            "asap",
            json!({"iss": "a", "aud": "b", "kid": "k", "privateKey": SECRET}),
        ),
        (
            "hawk",
            json!({"authId": "a", "authKey": SECRET, "algorithm": "md5"}),
        ),
        (
            "oauth1",
            json!({"consumerKey": "k", "signatureMethod": "RSA-SHA1", "privateKey": SECRET}),
        ),
        (
            "oauth1",
            json!({"consumerKey": "k", "consumerSecret": SECRET, "signatureMethod": "X"}),
        ),
        ("awsv4", json!({"secretKey": SECRET})),
        ("edgegrid", json!({"clientSecret": SECRET})),
        ("digest", json!({"password": SECRET})),
        ("ntlm", json!({"password": SECRET})),
    ] {
        let auth = auth(kind, params);
        let signer = Signer::new(&auth).unwrap();
        assert!(!format!("{signer:?}").contains(SECRET), "{kind}");
        assert!(format!("{signer:?}").contains(kind));
        if let Err(error) = sign(&auth, &mut request("GET", "http://a/"), 0, "n") {
            let shown = format!("{error} {error:?}");
            assert!(!shown.contains(SECRET), "{shown}");
        } else {
            assert!(matches!(kind, "basic" | "bearer"), "{kind}");
        }
    }
}

#[test]
fn missing_credentials_are_named_and_leave_the_request_alone() {
    for (kind, missing) in [
        ("bearer", "token"),
        ("apikey", "API key name"),
        ("oauth2", "access token"),
        ("jwt", "JWT algorithm"),
        ("asap", "key ID (kid)"),
        ("hawk", "Hawk Auth ID"),
        ("oauth1", "consumer key"),
        ("awsv4", "AWS access key"),
        ("edgegrid", "EdgeGrid access token"),
        ("digest", "username"),
        ("ntlm", "username"),
    ] {
        let mut request = request("GET", "http://a/?x=1");
        request.headers.push("Authorization", "Mine");
        let error = sign(&auth(kind, json!({})), &mut request, 0, "n").unwrap_err();
        assert!(matches!(error, AuthError::Missing(_)), "{kind}: {error:?}");
        assert_eq!(error.to_string(), format!("missing {missing}"));
        assert_eq!(authorization(&request), "Mine");
        assert_eq!(request.url.target(), "/?x=1");
    }
}

#[test]
fn unreadable_body_is_an_error_and_leaves_the_request_alone() {
    let path = std::env::temp_dir().join(format!("s1post-auth-gone-{}", std::process::id()));
    std::fs::write(&path, "data").unwrap();
    let mut body = Body::empty();
    body.push_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();

    for (kind, params) in [
        (
            "hawk",
            json!({"authId": "a", "authKey": "b", "includePayloadHash": true}),
        ),
        ("awsv4", json!({"accessKey": "a", "secretKey": "b"})),
        (
            "awsv4",
            json!({"accessKey": "a", "secretKey": "b", "addAuthDataToQuery": true}),
        ),
        (
            "edgegrid",
            json!({"accessToken": "a", "clientToken": "b", "clientSecret": "c"}),
        ),
        (
            "oauth1",
            json!({"consumerKey": "a", "consumerSecret": "b", "includeBodyHash": true}),
        ),
        (
            "digest",
            json!({"username": "u", "realm": "r", "nonce": "n", "qop": "auth-int"}),
        ),
    ] {
        let mut request = request("POST", "http://a/?X-Amz-Date=1&oauth_token=2");
        request.headers.push("Authorization", "Mine");
        request.body = body.clone();
        let error = sign(&auth(kind, params), &mut request, 0, "n").unwrap_err();
        assert!(matches!(error, AuthError::Body(_)), "{kind}: {error:?}");
        assert_eq!(authorization(&request), "Mine");
        assert_eq!(request.url.target(), "/?X-Amz-Date=1&oauth_token=2");
        assert_eq!(request.headers.len(), 1);
    }
}

#[test]
fn no_auth_does_nothing_and_unknown_kinds_are_refused() {
    for kind in ["", "noauth"] {
        let mut request = request("GET", "http://a/");
        request.headers.push("Authorization", "Mine");
        let mut signer = Signer::new(&auth(kind, json!({}))).unwrap();
        assert!(!signer.needs_pinned_connection());
        sign(&auth(kind, json!({})), &mut request, 0, "n").unwrap();
        assert_eq!(authorization(&request), "Mine");
        let refused = response(401, &[("WWW-Authenticate", "NTLM")]);
        assert_eq!(signer.review(&request, &refused).unwrap(), Verdict::Done);
    }
    let error = Signer::new(&auth("kerberos", json!({}))).unwrap_err();
    assert!(matches!(error, AuthError::Unsupported(kind) if kind == "kerberos"));
}

/// Parameters of the wrong type and shattered challenges may only give errors, never crash the app.
#[test]
fn random_settings_and_challenges_never_panic() {
    const KEYS: &str = "username password domain workstation realm nonce algorithm qop opaque \
        clientNonce nonceCount token key value in accessToken tokenType addTokenTo headerPrefix \
        header payload secret isSecretBase64Encoded privateKey queryParamKey alg kid iss sub aud \
        exp claims authId authKey extraData app delegation timestamp includePayloadHash \
        consumerKey consumerSecret tokenSecret signatureMethod version callback verifier \
        includeBodyHash addParamsToHeader addEmptyParamsToSign accessKey secretKey sessionToken \
        region service addAuthDataToQuery clientToken clientSecret headersToSign baseURL \
        maxBodySize";
    const WORDS: [&str; 24] = [
        "Digest",
        "NTLM",
        "Basic",
        "realm",
        "nonce",
        "qop",
        "stale",
        "algorithm",
        "=",
        "==",
        ",",
        " ",
        "\"",
        "\\",
        "é",
        "🔑",
        "true",
        "auth-int",
        "MD5-sess",
        "SHA-512-256",
        "TlRMTVNTUAACAAAA",
        "TlRMTVNTUAACAAAADAAMADgAAAAFgomiASNFZ4mrze8=",
        "////////",
        "\t",
    ];
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut below = |limit: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % limit as u64) as usize
    };
    let keys: Vec<&str> = KEYS.split_whitespace().collect();
    let kinds = [
        "basic", "bearer", "apikey", "oauth2", "jwt", "asap", "hawk", "oauth1", "awsv4",
        "edgegrid", "digest", "ntlm",
    ];
    for round in 0..20_000 {
        let kind = kinds[round % kinds.len()];
        let mut text = |most: usize| -> String {
            let count = below(most);
            (0..count).map(|_| WORDS[below(WORDS.len())]).collect()
        };
        let headers = [text(14), text(14), text(14)];
        let mut params = serde_json::Map::new();
        for key in &keys {
            let value = match below(12) {
                0 => Value::Null,
                1 => json!(true),
                2 => json!(-1.5e300),
                3 => json!(["a", null, {"é": 1}]),
                4 => json!({"iss": "x", "aud": []}),
                5 => json!("{\"a\":\"é\"}"),
                6 => json!("é%+&= \\\"\r\n"),
                7 => json!(["RS256", "HS512", "HMAC-SHA1", "SHA-256", "sha1", "query"][below(6)]),
                8 => json!(" , ,"),
                _ => continue,
            };
            params.insert(key.to_string(), value);
        }
        let mut signer = Signer::new(&auth(kind, Value::Object(params))).unwrap();
        let mut target = request("PoST", "https://[::1]:8443/%/..//%C4%91?&=&a&%zz=+&a=1#");
        target.body = "é=1&&=".to_string().into();
        for header in headers {
            let mut request = target.clone();
            let context = SignContext {
                now: at(0),
                nonce: &|length| "n".repeat(length),
            };
            let _ = signer.sign(&mut request, &context);
            let _ = signer.review(&request, &response(401, &[("WWW-Authenticate", &header)]));
        }
    }
}
