//! Multi-step logins (Digest, NTLM): when resending is allowed, counted by the requests the server receives.

mod support;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use s1post_testkit::Server;
use serde_json::{Value, json};
use support::{after, before, collection, get, item, run, scripted};

fn login(kind: &str) -> Value {
    json!({"type": kind, kind: [{"key": "username", "value": "u"}, {"key": "password", "value": "p"}]})
}

fn ask(challenge: &str) -> Value {
    json!({"status": 401, "headers": [["WWW-Authenticate", challenge]]})
}

fn digest(nonce: &str) -> Value {
    ask(&format!(
        "Digest realm=\"r\", nonce=\"{nonce}\", qop=\"auth\""
    ))
}

fn moved(status: u16, to: &str) -> Value {
    json!({"status": status, "headers": [["Location", to]]})
}

fn ok() -> Value {
    json!({"status": 200})
}

fn with(mut item: Value, method: &str, auth: Value) -> Value {
    item["request"]["method"] = method.into();
    item["request"]["auth"] = auth;
    item
}

/// Each send the server got: method, path, and for signed Digest the nonce and count.
fn trail(server: &Server) -> Vec<String> {
    let field = |text: &str, name: &str| {
        let (_, rest) = text.split_once(&format!(" {name}=")).unwrap();
        let value = rest.split(',').next().unwrap();
        value.trim_matches('"').trim_start_matches('0').to_owned()
    };
    let requests = server.requests();
    let line = |it: &s1post_testkit::Recorded| {
        let signed = it.header("authorization").map(|text| {
            if text.starts_with("Digest") {
                format!(" {} {}", field(text, "nonce"), field(text, "nc"))
            } else {
                " signed".into()
            }
        });
        let signed = signed.unwrap_or_default();
        format!("{} {}{signed}", it.method(), it.target())
    };
    requests.iter().map(line).collect()
}

/// The server accepts the POST and redirects to a result page that answers 401.
#[tokio::test]
async fn an_accepted_post_is_never_sent_again_with_digest() {
    let server = Server::with_replies(&json!({
        "/xem": [digest("n1"), ok()],
        "/dat": moved(302, "/xong"),
        "/xong": digest("n2"),
    }));
    let mut all = collection(&[
        get("Xem", "/xem"),
        item(
            "Đặt",
            json!({"method": "POST", "url": "{{base}}/dat", "body": {"mode": "raw", "raw": "đơn"}}),
            json!([after("console.log(pm.response.code);")]),
        ),
        get("Xem lại", "/xem"),
    ]);
    all["auth"] = login("digest");
    let ran = run(&server, all).await;
    assert_eq!(
        trail(&server),
        [
            "GET /xem",
            "GET /xem n1 1",
            "POST /dat n1 2",
            "GET /xong n1 2",
            // The nonce was accepted, so it stays in use.
            "GET /xem n1 3",
        ]
    );
    assert_eq!(ran.console(), ["401"]);
}

#[tokio::test]
async fn an_accepted_post_is_never_sent_again_before_logging_in() {
    for (kind, asked) in [("digest", digest("n1")), ("ntlm", ask("NTLM"))] {
        let server = Server::with_replies(&json!({"/dat": moved(303, "/xong"), "/xong": asked}));
        let post = with(get("Đặt", "/dat"), "POST", login(kind));
        let ran = run(&server, collection(&[post])).await;
        assert_eq!(trail(&server), ["POST /dat", "GET /xong"], "{kind}");
        let warnings = ran.warnings();
        assert!(
            warnings.len() == 1 && warnings[0].contains("POST, so it was not sent again"),
            "{warnings:?}"
        );
    }
}

/// After a 307 the POST was not handled yet, and resending a GET does no harm.
#[tokio::test]
async fn a_request_nobody_has_handled_logs_in_after_a_redirect() {
    for (method, status) in [("POST", 307), ("GET", 302)] {
        let server =
            Server::with_replies(&json!({"/a": moved(status, "/b"), "/b": [digest("n1"), ok()]}));
        let request = with(get("A", "/a"), method, login("digest"));
        run(&server, collection(&[request])).await;
        let turn = ["/a", "/b", "/a n1 1", "/b n1 1"];
        assert_eq!(trail(&server), turn.map(|it| format!("{method} {it}")));
    }
}

fn ntlm_challenge() -> String {
    let mut message = b"NTLMSSP\0\x02\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    message.extend(0xa289_8205_u32.to_le_bytes());
    message.extend(b"\x01\x23\x45\x67\x89\xab\xcd\xef\0\0\0\0\0\0\0\0");
    message.extend([20, 0, 20, 0, 48, 0, 0, 0]);
    message.extend(b"\x02\0\x0c\0D\0o\0m\0a\0i\0n\0\0\0\0\0");
    format!("NTLM {}", STANDARD.encode(message))
}

#[tokio::test]
async fn an_accepted_post_is_never_sent_again_with_ntlm() {
    let server = Server::with_replies(&json!({
        "/dat": [ask("NTLM"), ask(&ntlm_challenge()), moved(302, "/xong")],
        "/xong": ask("NTLM"),
    }));
    let post = with(get("Đặt", "/dat"), "POST", login("ntlm"));
    run(&server, collection(&[post])).await;
    assert_eq!(
        trail(&server),
        [
            "POST /dat",
            "POST /dat signed",
            "POST /dat signed",
            "GET /xong signed"
        ]
    );
}

/// Another host's challenge must not sign later requests to this one.
#[tokio::test]
async fn a_challenge_from_another_server_is_not_remembered_for_this_one() {
    let far = Server::with_replies(&json!({"/b": digest("xa")}));
    let near = Server::with_replies(&json!({"/a": moved(302, &far.url("/b"))}));
    let mut all = collection(&[get("A", "/a"), get("B", "/c")]);
    all["auth"] = login("digest");
    run(&near, all).await;
    let seen = trail(&near);
    assert_eq!(seen.last().unwrap(), "GET /c", "{seen:?}");
}

/// Two concurrent requests share one login: one's 401 must not count against the other's signature.
#[tokio::test]
async fn requests_at_the_same_time_each_answer_their_own_challenge() {
    let slow = |nonce: &str, delay: u64| {
        let mut reply = digest(nonce);
        reply["delay"] = delay.into();
        reply
    };
    let server = Server::with_replies(&json!({
        "/a": [slow("n1", 50), ok()],
        "/b": [slow("n2", 250), ok()],
    }));
    let both = "const all = await Promise.all(['A', 'B'].map((it) => pm.execution.runRequest(it)));
        console.log(all.map((it) => it.code).join());";
    let mut all = collection(&[
        scripted("Đầu", "/dau", &[before(both)]),
        get("A", "/a"),
        get("B", "/b"),
    ]);
    all["auth"] = login("digest");
    let ran = run(&server, all).await;
    assert_eq!(ran.console(), ["200,200"]);
}
