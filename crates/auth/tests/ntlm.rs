//! All three NTLM sends with fake responses. The NTLMv2 computation is checked against MS-NLMP in
//! src/ntlm_message.rs.

#[allow(dead_code)]
mod common;

use common::*;
use s1post_auth::{SignContext, Signer, Verdict};
use s1post_core::{Request, Response};
use serde_json::{Value, json};

const TARGET_INFO: [u8; 20] = *b"\x02\0\x0c\0D\0o\0m\0a\0i\0n\0\0\0\0\0";

fn server_challenge() -> String {
    let mut message = b"NTLMSSP\0\x02\0\0\0".to_vec();
    message.extend([0; 8]);
    message.extend(0xa289_8205_u32.to_le_bytes());
    message.extend(b"\x01\x23\x45\x67\x89\xab\xcd\xef");
    message.extend([0; 8]);
    message.extend([20, 0, 20, 0, 48, 0, 0, 0]);
    message.extend(TARGET_INFO);
    format!("NTLM {}", base64_text(&message))
}

fn unauthorized(challenge: &str) -> Response {
    response(401, &[("WWW-Authenticate", challenge)])
}

fn original() -> Request {
    let mut request = request("GET", "http://intranet/");
    request.headers.push("Authorization", "Mine");
    request
}

fn send(signer: &mut Signer) -> Vec<u8> {
    let mut request = original();
    let nonce = |length: usize| "abcdefghij"[..length].to_string();
    signer
        .sign(
            &mut request,
            &SignContext {
                now: at(1_700_000_000),
                nonce: &nonce,
            },
        )
        .unwrap();
    match authorization(&request) {
        "" => vec![],
        header => unbase64(header.strip_prefix("NTLM ").unwrap()),
    }
}

/// One field of a message, found through the length and offset written at the start.
fn field(message: &[u8], at: usize) -> &[u8] {
    let length = u16::from_le_bytes([message[at], message[at + 1]]) as usize;
    let offset = u32::from_le_bytes(message[at + 4..at + 8].try_into().unwrap()) as usize;
    &message[offset..offset + length]
}

fn wide(text: &[u8]) -> String {
    let units: Vec<u16> = text
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16(&units).unwrap()
}

/// Goes through all three sends and returns the first and third messages.
fn handshake(params: Value) -> (Vec<u8>, Vec<u8>) {
    let mut signer = Signer::new(&auth("ntlm", params)).unwrap();
    assert!(signer.needs_pinned_connection());
    assert!(send(&mut signer).is_empty());
    let first = signer.review(&original(), &unauthorized("NTLM")).unwrap();
    assert_eq!(first, Verdict::Resend);
    let negotiate = send(&mut signer);
    let second = signer
        .review(&original(), &unauthorized(&server_challenge()))
        .unwrap();
    assert_eq!(second, Verdict::Resend);
    let authenticate = send(&mut signer);
    // Wrong password: the server asks for NTLM again, and there must be no further attempt.
    let third = signer.review(&original(), &unauthorized("NTLM")).unwrap();
    assert_eq!(third, Verdict::Done);
    (negotiate, authenticate)
}

#[test]
fn three_steps_carry_domain_user_and_workstation() {
    let (negotiate, authenticate) = handshake(json!({
        "username": "User", "password": "Password", "domain": "Domain", "workstation": "pc1",
    }));
    assert_eq!(&negotiate[..12], b"NTLMSSP\0\x01\0\0\0");
    assert_eq!(field(&negotiate, 16), b"DOMAIN");
    assert_eq!(field(&negotiate, 24), b"PC1");

    assert_eq!(&authenticate[..12], b"NTLMSSP\0\x03\0\0\0");
    assert_eq!(wide(field(&authenticate, 28)), "DOMAIN");
    assert_eq!(wide(field(&authenticate, 36)), "User");
    assert_eq!(wide(field(&authenticate, 44)), "PC1");
    let (lm, nt) = (field(&authenticate, 12), field(&authenticate, 20));
    assert_eq!(&lm[16..], b"abcdefgh");
    // 2023-11-14 22:13:20 UTC in 100 nanosecond units since 1601.
    assert_eq!(&nt[24..32], 133_444_736_000_000_000_u64.to_le_bytes());
    assert_eq!(&nt[32..40], b"abcdefgh");
    assert_eq!(&nt[44..64], TARGET_INFO);
}

#[test]
fn domain_written_inside_username() {
    for (params, domain, user) in [
        (
            json!({"username": "corp\\an", "password": "p"}),
            "CORP",
            "an",
        ),
        (
            json!({"username": "an@corp.vn", "password": "p"}),
            "CORP.VN",
            "an",
        ),
        (
            json!({"username": "a@b", "domain": "x", "password": "p"}),
            "X",
            "a@b",
        ),
        (json!({"username": "an", "password": "p"}), "", "an"),
        (
            json!({"username": "đặng", "domain": "miền", "password": "p"}),
            "MIỀN",
            "đặng",
        ),
    ] {
        let (negotiate, authenticate) = handshake(params);
        assert_eq!(wide(field(&authenticate, 28)), domain);
        assert_eq!(wide(field(&authenticate, 36)), user);
        // The first message only carries ASCII, so accented names are left out of it.
        let plain = if domain.is_ascii() { domain } else { "" };
        assert_eq!(field(&negotiate, 16), plain.as_bytes());
    }
}

#[test]
fn finds_ntlm_among_other_challenges() {
    for challenge in ["Negotiate, NTLM", "Basic realm=\"NTLM, x\", ntlm"] {
        let mut signer = Signer::new(&auth("ntlm", json!({"username": "u"}))).unwrap();
        let verdict = signer
            .review(&original(), &unauthorized(challenge))
            .unwrap();
        assert_eq!(verdict, Verdict::Resend, "{challenge}");
    }
}

#[test]
fn stops_when_ntlm_cannot_help() {
    let user = json!({"username": "u", "password": "p"});
    let off = json!({"username": "u", "password": "p", "disableRetryRequest": true});
    for (params, reply) in [
        (user.clone(), unauthorized("Basic realm=\"NTLM\"")),
        (user.clone(), unauthorized("Negotiate")),
        (user.clone(), response(401, &[])),
        (user.clone(), response(200, &[("WWW-Authenticate", "NTLM")])),
        (off, unauthorized("NTLM")),
        (json!({"password": "p"}), unauthorized("NTLM")),
    ] {
        let mut signer = Signer::new(&auth("ntlm", params)).unwrap();
        assert_eq!(signer.review(&original(), &reply).unwrap(), Verdict::Done);
    }
}

#[test]
fn garbage_challenge_is_reported() {
    let mut signer = Signer::new(&auth("ntlm", json!({"username": "u"}))).unwrap();
    signer.review(&original(), &unauthorized("NTLM")).unwrap();
    let error = signer
        .review(&original(), &unauthorized("NTLM Z2FyYmFnZQ=="))
        .unwrap_err();
    assert!(error.to_string().contains("NTLM"), "{error}");
}
