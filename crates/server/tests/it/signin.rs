//! Signing in through the browser: the server's own page, the code it hands back to the app, and
//! what that code is good for.

use std::time::Duration;

use apivo_server::testing::{Person, Reply, TestServer, two_factor_code};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::confirmed;

const BACK: &str = "http://127.0.0.1:50123/";
const VERIFIER: &str = "the-secret-the-app-keeps-to-itself-0123456789";
const STATE: &str = "state-1234567890";

fn challenge() -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER.as_bytes()))
}

fn encoded(fields: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

/// What the app puts on the address it opens.
fn asked<'a>(back: &'a str, challenge: &'a str, name: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("return", back),
        ("challenge", challenge),
        ("state", STATE),
        ("client", "app"),
        ("name", name),
    ]
}

async fn open(server: &TestServer, fields: &[(&str, &str)]) -> Reply {
    let path = format!("/sign-in?{}", encoded(fields));
    server.anonymous().send("GET", &path, vec![]).await
}

/// Posts the form as a browser on the server's own page does.
async fn post(server: &TestServer, origin: &str, fields: &[(&str, &str)]) -> Reply {
    let headers = [
        ("content-type", "application/x-www-form-urlencoded"),
        ("origin", origin),
    ];
    let body = encoded(fields).into_bytes();
    let client = server.anonymous().client;
    client
        .send("POST", "/sign-in", &headers, body)
        .await
        .expect("call the server")
}

async fn typed(server: &TestServer, more: &[(&str, &str)]) -> Reply {
    let challenge = challenge();
    let mut fields = asked(BACK, &challenge, "Lan's laptop");
    fields.extend_from_slice(more);
    let origin = format!("https://{}", server.address);
    post(server, &origin, &fields).await
}

async fn with_password(server: &TestServer, password: &str) -> Reply {
    let login = server.owner.login.clone();
    typed(
        server,
        &[("login", &login), ("password", password), ("stay", "on")],
    )
    .await
}

fn page(reply: &Reply) -> String {
    String::from_utf8(reply.body.clone()).unwrap()
}

fn header<'a>(reply: &'a Reply, name: &str) -> &'a str {
    reply
        .headers
        .get(name)
        .map_or("", |value| value.to_str().unwrap())
}

/// The code in the redirect back to the app.
fn code_from(reply: &Reply) -> String {
    assert_eq!(reply.status, 303, "{}", page(reply));
    let to = header(reply, "location");
    let query = to.strip_prefix(BACK).unwrap_or_else(|| panic!("{to}"));
    let fields: Vec<(String, String)> =
        url::form_urlencoded::parse(query.trim_start_matches('?').as_bytes())
            .into_owned()
            .collect();
    assert_eq!(fields[1], ("state".into(), STATE.into()), "{to}");
    assert_eq!(fields[0].0, "code", "{to}");
    fields[0].1.clone()
}

async fn trade(server: &TestServer, code: &str, verifier: &str) -> (u16, Value) {
    let body = json!({ "code": code, "verifier": verifier });
    server.anonymous().call("POST", "/token", body).await
}

fn signed_in(server: &TestServer, body: &Value) -> Person {
    server.owner.with(body["token"].as_str().unwrap())
}

fn assert_guarded(reply: &Reply) {
    let policy = header(reply, "content-security-policy");
    for part in [
        "default-src 'none'",
        "style-src 'sha256-",
        "form-action 'self' http://127.0.0.1:*",
        "frame-ancestors 'none'",
        "base-uri 'none'",
    ] {
        assert!(policy.contains(part), "{policy}");
    }
    assert_eq!(header(reply, "referrer-policy"), "same-origin");
    assert_eq!(header(reply, "cache-control"), "no-store");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_names_the_machine_without_running_anything_it_was_given() {
    let server = TestServer::start().await;
    let challenge = challenge();
    let name = "<script>alert(1)</script> \"Lan\"";
    let reply = open(&server, &asked(BACK, &challenge, name)).await;
    let html = page(&reply);
    assert_eq!(reply.status, 200, "{html}");
    assert_guarded(&reply);
    assert!(!html.contains("<script"), "{html}");
    assert!(
        html.contains("&lt;script&gt;alert(1)&lt;/script&gt; &quot;Lan&quot;"),
        "{html}"
    );
    assert!(html.contains("The app on"), "{html}");
    assert!(html.contains("name=\"password\""), "{html}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_browser_is_only_ever_sent_back_to_this_machine() {
    let server = TestServer::start().await;
    let challenge = challenge();
    let origin = format!("https://{}", server.address);
    for back in [
        "http://evil.test/",
        "http://127.0.0.1@evil.test/",
        "http://127.0.0.1:80@evil.test/",
        "http://127.0.0.1.evil.test:80/",
        "https://127.0.0.1:50123/",
        "http://localhost:50123/",
        "http://[::1]:50123/",
        "http://127.0.0.1/",
        "http://127.0.0.1:0/",
        "http://127.0.0.1:+80/",
        "http://127.0.0.1:50123",
        "http://127.0.0.1:50123/path",
        "http://127.0.0.1:50123/?x=1",
    ] {
        let mut fields = asked(back, &challenge, "x");
        let reply = open(&server, &fields).await;
        assert_eq!(reply.status, 400, "{back}");
        assert!(!page(&reply).contains("name=\"password\""), "{back}");
        assert_guarded(&reply);
        fields.push(("login", &server.owner.login));
        fields.push(("password", &server.owner.password));
        let reply = post(&server, &origin, &fields).await;
        assert_eq!(reply.status, 400, "{back}");
        assert_eq!(header(&reply, "location"), "", "{back}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_is_worth_one_session_and_a_second_use_takes_it_back() {
    let server = TestServer::start().await;
    let reply = with_password(&server, &server.owner.password).await;
    assert_guarded(&reply);
    let code = code_from(&reply);
    let (status, body) = trade(&server, &code, VERIFIER).await;
    assert_eq!(status, 200, "{body}");
    let person = signed_in(&server, &body);
    let (status, me) = person.get("/me").await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(me["key"]["kind"], "session");
    assert_eq!(me["key"]["name"], "Lan's laptop");

    let (status, body) = trade(&server, &code, VERIFIER).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(person.get("/me").await.0, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_needs_its_secret_and_lives_one_minute() {
    let server = TestServer::start().await;
    let password = server.owner.password.clone();
    let code = code_from(&with_password(&server, &password).await);
    let (status, body) = trade(&server, &code, "somebody else's secret").await;
    assert_eq!(status, 400, "{body}");
    // The one try is spent.
    assert_eq!(trade(&server, &code, VERIFIER).await.0, 400);

    let code = code_from(&with_password(&server, &password).await);
    server.clock.advance(Duration::from_secs(61));
    assert_eq!(trade(&server, &code, VERIFIER).await.0, 400);
    assert_eq!(trade(&server, "made up", VERIFIER).await.0, 400);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_password_stays_on_the_page_and_guessing_is_slowed() {
    let server = TestServer::start().await;
    for _ in 0..5 {
        let reply = with_password(&server, "not the password at all").await;
        assert_eq!(reply.status, 200);
        assert_eq!(header(&reply, "location"), "");
        assert!(page(&reply).contains("Wrong username or password."));
    }
    let reply = with_password(&server, "not the password at all").await;
    assert_eq!(reply.status, 429, "{}", page(&reply));
    assert!(page(&reply).contains("Too many tries. Wait"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_form_posted_by_another_website_is_refused() {
    let server = TestServer::start().await;
    let challenge = challenge();
    let mut fields = asked(BACK, &challenge, "x");
    fields.push(("login", &server.owner.login));
    fields.push(("password", &server.owner.password));
    for origin in ["https://evil.test", "null"] {
        let reply = post(&server, origin, &fields).await;
        assert_eq!(reply.status, 403, "{origin}");
        assert_eq!(header(&reply, "location"), "", "{origin}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_factor_is_asked_for_on_a_second_page() {
    let server = TestServer::start().await;
    confirmed(&server.owner).await;
    let (_, setup) = server
        .owner
        .call("POST", "/me/second-factor/start", json!({}))
        .await;
    let secret = setup["secret"].as_str().unwrap().to_owned();
    let code = || two_factor_code(&secret, server.clock.now());
    let (status, done) = server
        .owner
        .call(
            "POST",
            "/me/second-factor/confirm",
            json!({ "code": code() }),
        )
        .await;
    assert_eq!(status, 200, "{done}");
    server.clock.advance(Duration::from_secs(90));

    let password = server.owner.password.clone();
    let ticket = async || {
        let reply = with_password(&server, &password).await;
        let html = page(&reply);
        assert_eq!(reply.status, 200, "{html}");
        assert_eq!(header(&reply, "location"), "");
        assert!(html.contains("Two-factor code"), "{html}");
        assert!(!html.contains(&password), "the password came back");
        let after = html.split("name=\"ticket\" value=\"").nth(1).unwrap();
        after.split('"').next().unwrap().to_owned()
    };
    let held = ticket().await;
    let wrong = typed(&server, &[("ticket", &held), ("code", "000000x")]).await;
    assert!(page(&wrong).contains("That code is wrong or already used."));
    let right = code();
    let reply = typed(&server, &[("ticket", &held), ("code", &right)]).await;
    let traded = code_from(&reply);
    assert_eq!(trade(&server, &traded, VERIFIER).await.0, 200);
    // The ticket went with it.
    let reply = typed(&server, &[("ticket", &held), ("code", &right)]).await;
    assert!(page(&reply).contains("That took too long."));

    let late = ticket().await;
    server.clock.advance(Duration::from_secs(5 * 60 + 1));
    let reply = typed(&server, &[("ticket", &late), ("code", &code())]).await;
    assert!(page(&reply).contains("That took too long."));
    assert_eq!(header(&reply, "location"), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_dies_with_the_password_it_was_given_for() {
    let server = TestServer::start().await;
    let code = code_from(&with_password(&server, &server.owner.password).await);
    confirmed(&server.owner).await;
    let change = json!({ "old": server.owner.password, "new": format!("{VERIFIER}!") });
    let (status, body) = server.owner.call("POST", "/me/password", change).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = trade(&server, &code, VERIFIER).await;
    assert_eq!(status, 401, "{body}");
}
