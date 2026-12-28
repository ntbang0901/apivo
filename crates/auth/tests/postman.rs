//! Compared with real results from postman-runtime 7.57.0. How the data is made: tests/fixtures/generate.mjs.
//!
//! Private keys are not stored with the data, so the test keys differ from the ones the reference used. JWT is
//! therefore compared byte for byte in header and payload; HMAC signatures byte for byte too, while RSA and EC
//! signatures are verified with the public key. The RSA signature of OAuth 1 is opened to compare the hash of the base string.

#[allow(dead_code)]
mod common;

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use common::*;
use s1post_auth::{SignContext, Signer, Verdict};
use s1post_core::{Auth, Body, Request, WireUrl};
use serde_json::Value;

/// The time frozen while the data was generated.
const NOW: u64 = 1_700_000_000;

/// Deliberate differences from the reference. Each has its own test in the file of its type.
const DIFFERENT: &[(&str, &str, &str)] = &[
    (
        "digest",
        "challenge_bare_qop",
        "the reference ignores a qop without quotes",
    ),
    (
        "digest",
        "challenge_empty_opaque",
        "the reference ignores a qop without quotes",
    ),
    (
        "digest",
        "params_no_password",
        "the reference hashes the text \"undefined\" instead of an empty password",
    ),
    (
        "oauth1",
        "minimal",
        "the reference signs a default oauth_signature_method but does not send it",
    ),
    (
        "oauth1",
        "no_method",
        "the reference signs a default oauth_signature_method but does not send it",
    ),
    (
        "oauth1",
        "url_port_other",
        "the reference drops port 80 even with https, against RFC 5849 section 3.4.1.2",
    ),
    (
        "oauth1",
        "url_port_other_query",
        "the reference drops port 80 even with https, against RFC 5849 section 3.4.1.2",
    ),
];

fn pairs(value: &Value) -> Vec<(String, String)> {
    let text = |v: &Value| v.as_str().unwrap().to_string();
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| (text(&pair[0]), text(&pair[1])))
        .collect()
}

fn original(case: &Value) -> Request {
    let (request, url) = (&case["request"], &case["request"]["url"]);
    let text = |v: &Value| v.as_str().map(str::to_string);
    Request {
        method: text(&request["method"]).unwrap(),
        url: WireUrl {
            scheme: text(&url["scheme"]).unwrap(),
            username: None,
            password: None,
            host: text(&url["host"]).unwrap(),
            port: url["port"].as_u64().map(|port| port as u16),
            path: text(&url["path"]).unwrap(),
            query: text(&url["query"]),
            fragment: None,
        },
        headers: pairs(&request["headers"]).into_iter().collect(),
        body: Body::from(unbase64(request["body"].as_str().unwrap())),
    }
}

/// Header, payload and HMAC signature of a JWT.
type Token = (String, String, Option<String>);

/// Takes the JWT out of a piece of text, leaving a label as in the sample data.
fn take_token(text: &mut String) -> Option<Token> {
    let start = text.find("eyJ")?;
    let end = text[start..]
        .find(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c))
        .map_or(text.len(), |length| start + length);
    let token = text[start..end].to_string();
    text.replace_range(start..end, "{{jwt}}");

    let decode = |part: &str| BASE64_URL_SAFE_NO_PAD.decode(part).unwrap();
    let (input, signature) = token.rsplit_once('.').unwrap();
    let (header, payload) = input.split_once('.').unwrap();
    let [header, payload] = [header, payload].map(|part| String::from_utf8(decode(part)).unwrap());
    let algorithm: Value = serde_json::from_str(&header).unwrap();
    let algorithm = algorithm["alg"].as_str().unwrap();
    let key = match algorithm {
        "ES256" => "ec256",
        "ES384" => "ec384",
        "ES512" => "ec521",
        _ if algorithm.starts_with("HS") => {
            return Some((header, payload, Some(signature.to_string())));
        }
        _ => "rsa",
    };
    let valid = keys::verifies(algorithm, &keys::private(key), input, &decode(signature));
    assert!(valid, "the {algorithm} signature does not match the key");
    Some((header, payload, None))
}

/// Replaces the RSA signature of OAuth 1 with the hash inside it.
fn open_oauth_signature(text: &mut String) {
    const NAME: &str = "oauth_signature=\"";
    let start = text.find(NAME).unwrap() + NAME.len();
    let end = start + text[start..].find('"').unwrap();
    let signature = text[start..end]
        .replace("%2B", "+")
        .replace("%2F", "/")
        .replace("%3D", "=");
    let opened: String = keys::open_rsa(&unbase64(&signature))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    text.replace_range(start..end, &format!("{{{{rsa:{opened}}}}}"));
}

type Seen = (String, Vec<(String, String)>, Vec<u8>, Option<Token>);

fn seen(request: &Request, kind: &str) -> Seen {
    let mut target = request.url.target();
    let mut token = take_token(&mut target);
    let mut headers: Vec<_> = request
        .headers
        .iter()
        .filter(|h| !h.name.eq_ignore_ascii_case("host"))
        .map(|h| (h.name.clone(), h.value.clone()))
        .collect();
    for (_, value) in &mut headers {
        token = token.or(take_token(value));
        if value.contains("oauth_signature_method=\"RSA") && !value.contains("{{rsa:") {
            open_oauth_signature(value);
        }
    }
    match kind {
        "awsv4" => headers.sort(),
        // When the data was generated, Content-Type was added after signing, so it is last.
        "oauth1" => headers.sort_by_key(|(name, _)| name.eq_ignore_ascii_case("content-type")),
        _ => {}
    }
    let body = request.body.read_all().unwrap().to_vec();
    (target, headers, body, token)
}

fn expected(sent: &Value, original: &Request, kind: &str) -> Seen {
    let (path, query) = match sent["target"].as_str().unwrap().split_once('?') {
        Some((path, query)) => (path, Some(query.to_string())),
        None => (sent["target"].as_str().unwrap(), None),
    };
    let mut request = original.clone();
    request.url.path = path.into();
    request.url.query = query;
    request.headers = pairs(&sent["headers"]).into_iter().collect();
    if let Some(body) = sent["body"].as_str() {
        request.body = Body::from(unbase64(body));
    }
    let mut expected = seen(&request, kind);
    expected.3 = sent.get("jwt").map(|token| {
        let text = |name: &str| token[name].as_str().map(str::to_string);
        (
            text("header").unwrap(),
            text("payload").unwrap(),
            text("signature"),
        )
    });
    expected
}

/// Runs the whole sign, send, sign again loop of one case. Returns the first difference.
fn mismatch(case: &Value) -> Option<String> {
    let kind = case["auth"]["kind"].as_str().unwrap();
    let auth = Auth {
        kind: kind.into(),
        params: case["auth"]["params"].as_object().unwrap().clone(),
    };
    let nonce = case["nonce"].as_str().unwrap_or("k3yb0ard").to_string();
    let context = SignContext {
        now: at(NOW),
        nonce: &|_| nonce.clone(),
    };
    let original = original(case);
    let mut signer = Signer::new(&auth).unwrap();
    let sent = case["sent"].as_array().unwrap();
    for (turn, one) in sent.iter().enumerate() {
        let mut request = original.clone();
        let result = signer.sign(&mut request, &context);
        if result.is_err() {
            assert_eq!(
                seen(&request, kind),
                seen(&original, kind),
                "signing failed but the request was still changed"
            );
        }
        let (ours, theirs) = (seen(&request, kind), expected(one, &original, kind));
        if ours != theirs {
            return Some(format!(
                "turn {turn}: {result:?}\n    ours      {ours:?}\n    reference {theirs:?}"
            ));
        }
        let reply =
            case["replies"].get(turn.min(case["replies"].as_array().map_or(1, Vec::len) - 1));
        let reply = match reply {
            Some(reply) => {
                let headers = reply.get("headers").map(pairs).unwrap_or_default();
                let headers: Vec<_> = headers
                    .iter()
                    .map(|(n, v)| (n.as_str(), v.as_str()))
                    .collect();
                response(reply["status"].as_u64().unwrap() as u16, &headers)
            }
            None => response(200, &[]),
        };
        let verdict = signer.review(&request, &reply).unwrap_or(Verdict::Done);
        let wanted = if turn + 1 < sent.len() {
            Verdict::Resend
        } else {
            Verdict::Done
        };
        if verdict != wanted {
            return Some(format!("turn {turn}: {verdict:?} instead of {wanted:?}"));
        }
    }
    None
}

fn check(kind: &str) {
    let path = format!(
        "{}/tests/fixtures/postman/{kind}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut text = std::fs::read_to_string(path).unwrap();
    for name in ["rsa-pkcs8", "rsa-pkcs1", "ec256", "ec384", "ec521"] {
        if text.contains(&format!("{{{{{name}")) {
            let pem = keys::pem(name);
            let base64: String = pem.lines().filter(|line| !line.starts_with('-')).collect();
            text = text
                .replace(&format!("{{{{{name}}}}}"), &pem.replace('\n', "\\n"))
                .replace(&format!("{{{{{name}:line}}}}"), &pem.replace('\n', ""))
                .replace(&format!("{{{{{name}:base64}}}}"), &base64);
        }
    }
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut wrong = vec![];
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        let known = DIFFERENT.iter().any(|(k, i, _)| *k == kind && *i == id);
        match mismatch(case) {
            Some(why) if !known => wrong.push(format!("{id}: {why}")),
            None if known => wrong.push(format!(
                "{id}: now matches the reference, remove it from DIFFERENT"
            )),
            _ => {}
        }
    }
    let shown: Vec<String> = wrong
        .iter()
        .map(|w| w.chars().take(1500).collect())
        .collect();
    assert!(
        wrong.is_empty(),
        "{} / {} cases differ from the reference:\n{}",
        wrong.len(),
        cases.len(),
        shown.join("\n")
    );
}

macro_rules! kinds {
    ($($kind:ident)*) => { $(#[test] fn $kind() { check(stringify!($kind)); })* };
}

kinds!(basic bearer apikey oauth2 jwt asap hawk oauth1 awsv4 edgegrid digest ntlm);
