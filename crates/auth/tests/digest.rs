#[allow(dead_code)]
mod common;

use common::*;
use s1post_auth::{DigestMemory, SignContext, Signer, Verdict};
use s1post_core::{Body, Request, Response};
use serde_json::{Value, json};

const CNONCE: &str = "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ";

struct Session {
    signer: Signer,
    original: Request,
}

impl Session {
    fn new(params: Value) -> Self {
        Self {
            signer: Signer::new(&auth("digest", params)).unwrap(),
            original: request("GET", "http://www.example.org/dir/index.html"),
        }
    }

    fn user() -> Self {
        Self::new(json!({"username": "Mufasa", "password": "Circle of Life"}))
    }

    fn send(&mut self) -> Request {
        let mut request = self.original.clone();
        let nonce = |_| CNONCE.to_string();
        let context = SignContext {
            now: at(0),
            nonce: &nonce,
        };
        self.signer.sign(&mut request, &context).unwrap();
        request
    }

    fn receive(&mut self, reply: &Response) -> Verdict {
        self.signer.review(&self.original, reply).unwrap()
    }

    /// Takes a challenge and then answers it.
    fn answer(&mut self, challenge: &str) -> String {
        self.send();
        assert_eq!(
            self.receive(&refusal(challenge)),
            Verdict::Resend,
            "{challenge}"
        );
        authorization(&self.send()).to_string()
    }
}

fn refusal(challenge: &str) -> Response {
    response(401, &[("WWW-Authenticate", challenge)])
}

fn field<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = header.split_once(&format!("{name}="))?;
    Some(match rest.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => rest.split(',').next()?,
    })
}

const RFC: &str = r#"realm="http-auth@example.org", qop="auth, auth-int", nonce="7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v", opaque="FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS""#;
const MD5_ANSWER: &str = "8ca523f5e9506fed4657c9700eebdbec";
const SHA256_ANSWER: &str = "753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1";

/// RFC 7616 section 3.9.1. The server gives two challenges, one per line, preferring SHA-256.
#[test]
fn rfc_7616_two_challenges() {
    let sha256 = format!("Digest {RFC}, algorithm=SHA-256");
    let md5 = format!("Digest {RFC}, algorithm=MD5");
    let reply = response(
        401,
        &[("WWW-Authenticate", &sha256), ("WWW-Authenticate", &md5)],
    );

    let mut session = Session::user();
    assert_eq!(authorization(&session.send()), "");
    assert_eq!(session.receive(&reply), Verdict::Resend);
    assert_eq!(
        authorization(&session.send()),
        format!(
            r#"Digest username="Mufasa", realm="http-auth@example.org", nonce="7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v", uri="/dir/index.html", algorithm="SHA-256", qop=auth, nc=00000001, cnonce="{CNONCE}", response="{SHA256_ANSWER}", opaque="FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS""#
        )
    );

    // When the user picks MD5, follow the user.
    let mut session = Session::new(
        json!({"username": "Mufasa", "password": "Circle of Life", "algorithm": "MD5"}),
    );
    session.send();
    session.receive(&reply);
    assert_eq!(
        field(authorization(&session.send()), "response"),
        Some(MD5_ANSWER)
    );
}

/// RFC 7616 section 3.9.2, with the figures of the erratum https://www.rfc-editor.org/errata/eid4897.
#[test]
fn rfc_7616_sha_512_256_with_accents() {
    let params = json!({
        "username": "Jäsøn Doe", "password": "Secret, or not?",
        "clientNonce": "NTg6RKcb9boFIAS3KrFK9BGeh+iDa/sm6jUMp2wds69v",
    });
    let mut session = Session::new(params);
    session.original = request("GET", "http://api.example.org/doe.json");
    let header = session.answer(
        r#"Digest realm="api@example.org", qop="auth", algorithm=SHA-512-256, nonce="5TsQWLVdgBdmrQ0XsxbDODV+57QdFR34I9HAbC/RVvkK", opaque="HRPCssKJSGjCrkzDg8OhwpzCiGPChXYjwrI2QmXDnsOS", charset=UTF-8, userhash=true"#,
    );
    assert_eq!(field(&header, "username"), Some("Jäsøn Doe"));
    assert_eq!(
        field(&header, "response"),
        Some("3798d4131c277846293534c3edc11bd8a5e4cdcbff78b05db9d95eeb1cec68a5")
    );
}

/// RFC 2617 section 3.5, and the computation when the server sends no `qop` (section 3.2.2.1).
#[test]
fn rfc_2617_with_and_without_qop() {
    let params = json!({
        "username": "Mufasa", "password": "Circle Of Life", "clientNonce": "0a4f113b",
    });
    let challenge =
        r#"Digest realm="testrealm@host.com", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093""#;
    let with_qop =
        Session::new(params.clone()).answer(&format!(r#"{challenge}, qop="auth,auth-int""#));
    assert_eq!(
        field(&with_qop, "response"),
        Some("6629fae49393a05397450978507c4ef1")
    );
    // md5(md5(user:realm:pass):nonce:md5(GET:uri)), recomputed with node:crypto.
    let without_qop = Session::new(params).answer(challenge);
    assert_eq!(
        field(&without_qop, "response"),
        Some("670fd8c2df070c60b045671b8b24ff02")
    );
    assert!(!without_qop.contains("qop=") && !without_qop.contains("nc="));
}

#[test]
fn session_algorithm_and_auth_int_cover_nonce_and_body() {
    let mut session = Session::user();
    session.original.method = "POST".into();
    session.original.body = Body::from("hello");
    let header =
        session.answer(r#"Digest realm="r", nonce="n", qop="auth-int", algorithm=MD5-sess"#);
    // Checked against a result computed with node:crypto by the formula of RFC 7616 section 3.4.
    assert_eq!(
        field(&header, "response"),
        Some("bfaca04874ce8fbda5fdf8db08503e33")
    );
    assert_eq!(field(&header, "qop"), Some("auth-int"));
    assert_eq!(field(&header, "algorithm"), Some("MD5-sess"));

    let header = Session::user().answer(r#"Digest realm="r", nonce="n", algorithm=SHA-256-sess"#);
    assert_eq!(
        field(&header, "response"),
        Some("063db2ff00d328dcc3a9036f199883fbfea57017bf1f01bc12b22b5e9b9ee93a")
    );
    // The server needs cnonce to recompute the session key, even without qop.
    assert_eq!(field(&header, "cnonce"), Some(CNONCE));
}

#[test]
fn reads_challenges_however_they_are_written() {
    let digest = format!("Digest {RFC}");
    for challenge in [
        format!(r#"Basic realm="a, Digest b", {digest}"#),
        format!("Negotiate, NTLM, {digest}, Bearer"),
        format!("dIgEsT {}", RFC.replace("=\"", " = \"")),
        digest.replace(r#"qop="auth, auth-int""#, "qop=auth"),
        digest.replace(", ", " ,\t"),
        digest.replace(", ", ","),
    ] {
        let header = Session::user().answer(&challenge);
        assert_eq!(field(&header, "response"), Some(MD5_ANSWER), "{challenge}");
    }
}

#[test]
fn sends_back_quoted_text_exactly_as_received() {
    let header = Session::user().answer(r#"Digest realm="a \"b\", c", nonce="n", opaque="x\\y""#);
    assert!(
        header.contains(r#"realm="a \"b\", c", nonce="n""#),
        "{header}"
    );
    assert!(header.ends_with(r#"opaque="x\\y""#), "{header}");
}

#[test]
fn username_with_quote_stays_one_field() {
    let mut session = Session::new(json!({"username": "a\"b\\c", "password": "p"}));
    let header = session.answer(r#"Digest realm="r", nonce="n""#);
    assert!(
        header.starts_with(r#"Digest username="a\"b\\c", realm="r""#),
        "{header}"
    );
}

#[test]
fn skips_unknown_algorithms_and_says_so_when_none_is_left() {
    let mut session = Session::user();
    session.send();
    let unknown = r#"Digest realm="r", nonce="n", algorithm=SHA-1"#;
    let both = response(
        401,
        &[
            ("WWW-Authenticate", unknown),
            ("WWW-Authenticate", &format!("Digest {RFC}")),
        ],
    );
    assert_eq!(session.receive(&both), Verdict::Resend);
    assert_eq!(
        field(authorization(&session.send()), "response"),
        Some(MD5_ANSWER)
    );

    let mut session = Session::user();
    session.send();
    let error = session
        .signer
        .review(&session.original, &refusal(unknown))
        .unwrap_err();
    assert!(error.to_string().contains("SHA-1"), "{error}");
}

#[test]
fn missing_password_is_an_empty_password() {
    let challenge = r#"Digest realm="r", nonce="n", qop=auth"#;
    let missing = Session::new(json!({"username": "u"})).answer(challenge);
    let empty = Session::new(json!({"username": "u", "password": ""})).answer(challenge);
    assert_eq!(missing, empty);
    // md5(md5("u:r:"):n:00000001:cnonce:auth:md5("GET:/dir/index.html"))
    assert_eq!(
        field(&missing, "response"),
        Some("1d46f6eae5a8dbbf5c8851a67f49a1e5")
    );
}

#[test]
fn wrong_password_ends_after_one_answer() {
    let mut session = Session::user();
    session.answer(r#"Digest realm="r", nonce="n1", qop="auth""#);
    let again = refusal(r#"Digest realm="r", nonce="n2", qop="auth""#);
    assert_eq!(session.receive(&again), Verdict::Done);
}

#[test]
fn stale_nonce_is_answered_again_with_the_new_nonce() {
    let mut session = Session::user();
    session.answer(r#"Digest realm="r", nonce="n1", qop="auth""#);
    let stale = refusal(r#"Digest realm="r", nonce="n2", qop="auth", stale=TRUE"#);
    assert_eq!(session.receive(&stale), Verdict::Resend);
    let header = session.send();
    assert_eq!(field(authorization(&header), "nonce"), Some("n2"));
    assert_eq!(field(authorization(&header), "nc"), Some("00000001"));
}

#[test]
fn counter_grows_while_the_nonce_is_reused() {
    let mut session = Session::user();
    let first = session.answer(&format!("Digest {RFC}"));
    let second = authorization(&session.send()).to_string();
    let third = authorization(&session.send()).to_string();
    let counters = [&first, &second, &third].map(|header| field(header, "nc"));
    assert_eq!(
        counters,
        [Some("00000001"), Some("00000002"), Some("00000003")]
    );
    assert_ne!(field(&first, "response"), field(&second, "response"));
}

#[test]
fn the_next_request_signs_at_once_with_the_known_nonce() {
    let memory = DigestMemory::default();
    let next = |params: Value| {
        let mut session = Session::new(params);
        session.signer = session.signer.sharing(&memory);
        session
    };
    let user = json!({"username": "Mufasa", "password": "Circle of Life"});
    let shown = |request: &Request| {
        let header = authorization(request);
        let pick = |name| field(header, name).unwrap_or_default().to_owned();
        format!("{} {}", pick("nonce"), pick("nc"))
    };
    let mut first = next(user.clone());
    first.answer(r#"Digest realm="r", nonce="n1", qop="auth""#);
    let mut second = next(user.clone());
    assert_eq!(shown(&second.send()), "n1 00000002");

    // A stale nonce is answered with the new challenge exactly once.
    let fresh = refusal(r#"Digest realm="r", nonce="n2", qop="auth""#);
    assert_eq!(second.receive(&fresh), Verdict::Resend);
    assert_eq!(shown(&second.send()), "n2 00000001");
    assert_eq!(second.receive(&fresh), Verdict::Done);

    // After a final rejection, the next request starts over.
    let mut third = next(user);
    assert_eq!(authorization(&third.send()), "");
    assert_eq!(third.receive(&fresh), Verdict::Resend);
}

#[test]
fn preset_realm_and_nonce_sign_the_first_request() {
    let mut session = Session::new(json!({
        "username": "Mufasa", "password": "Circle of Life", "realm": "http-auth@example.org",
        "nonce": "7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v", "qop": "auth",
        "nonceCount": "1", "opaque": "op",
    }));
    let first = session.send();
    assert_eq!(field(authorization(&first), "response"), Some(MD5_ANSWER));
    assert_eq!(field(authorization(&first), "nc"), Some("00000001"));

    // When the preset nonce is rejected, use the server's new value.
    let fresh = refusal(r#"Digest realm="other", nonce="fresh", qop="auth""#);
    assert_eq!(session.receive(&fresh), Verdict::Resend);
    let second = session.send();
    assert_eq!(field(authorization(&second), "realm"), Some("other"));
    assert_eq!(field(authorization(&second), "nonce"), Some("fresh"));
    assert_eq!(session.receive(&fresh), Verdict::Done);
}

#[test]
fn answers_403_and_nothing_else() {
    let challenge = format!("Digest {RFC}");
    for (status, expected) in [
        (403, Verdict::Resend),
        (200, Verdict::Done),
        (407, Verdict::Done),
        (500, Verdict::Done),
    ] {
        let mut session = Session::user();
        session.send();
        let reply = response(status, &[("WWW-Authenticate", &challenge)]);
        assert_eq!(session.receive(&reply), expected, "{status}");
    }
}

#[test]
fn does_not_retry_when_told_or_when_impossible() {
    let challenge = refusal(&format!("Digest {RFC}"));
    let mut off =
        Session::new(json!({"username": "u", "password": "p", "disableRetryRequest": true}));
    off.send();
    assert_eq!(off.receive(&challenge), Verdict::Done);

    let mut session = Session::user();
    session.send();
    assert_eq!(
        session.receive(&refusal("Basic realm=\"r\"")),
        Verdict::Done
    );
    assert_eq!(session.receive(&response(401, &[])), Verdict::Done);

    let mut nobody = Signer::new(&auth("digest", json!({}))).unwrap();
    let original = request("GET", "http://a/");
    assert_eq!(nobody.review(&original, &challenge).unwrap(), Verdict::Done);
    assert!(!nobody.needs_pinned_connection());
}
