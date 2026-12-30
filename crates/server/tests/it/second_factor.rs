//! Two-factor sign-in: turning it on, what a code is good for, and what it takes to get in without
//! the authenticator.

use std::time::Duration;

use apivo_server::testing::{Person, TestServer, two_factor_code};
use serde_json::{Value, json};

use crate::{
    binary::{run, set_up, text},
    support::confirmed,
};

const PASSWORD: &str = "the password of the test server owner";

fn code(server: &TestServer, secret: &str) -> String {
    two_factor_code(secret, server.clock.now())
}

/// Turns it on for the owner and returns the secret and the recovery codes.
async fn turned_on(server: &TestServer, who: &Person) -> (String, Vec<String>) {
    confirmed(who).await;
    let (status, setup) = who.call("POST", "/me/second-factor/start", json!({})).await;
    assert_eq!(status, 200, "{setup}");
    let secret = setup["secret"].as_str().unwrap().to_owned();
    let uri = setup["uri"].as_str().unwrap();
    assert!(uri.starts_with("otpauth://totp/apivo:"), "{uri}");
    assert!(
        uri.contains(&format!("secret={secret}&issuer=apivo")),
        "{uri}"
    );
    let typed = json!({ "code": code(server, &secret) });
    let (status, done) = who.call("POST", "/me/second-factor/confirm", typed).await;
    assert_eq!(status, 200, "{done}");
    let codes = done["codes"].as_array().unwrap();
    (
        secret,
        codes
            .iter()
            .map(|one| one.as_str().unwrap().into())
            .collect(),
    )
}

/// The status and body of signing in as the owner with `code`, if any.
async fn sign_in(server: &TestServer, password: &str, code: Option<&str>) -> (u16, Value) {
    let mut asked = json!({ "login": server.owner.login, "password": password, "stay": true });
    if let Some(code) = code {
        asked["code"] = json!(code);
    }
    server.anonymous().call("POST", "/login", asked).await
}

fn asks_for_a_code(answer: &(u16, Value)) -> bool {
    answer.1["error"]["code"] == "confirm" && answer.1["error"]["detail"]["need"] == "code"
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_changes_until_a_code_from_the_authenticator_is_typed() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    // Turning it on needs the password just typed.
    let (status, body) = owner
        .call("POST", "/me/second-factor/start", json!({}))
        .await;
    assert_eq!(
        body["error"]["detail"]["need"], "password",
        "{status} {body}"
    );

    confirmed(owner).await;
    let (_, setup) = owner
        .call("POST", "/me/second-factor/start", json!({}))
        .await;
    let wrong = json!({ "code": "000000" });
    let right = code(&server, setup["secret"].as_str().unwrap());
    if right != "000000" {
        let (status, body) = owner.call("POST", "/me/second-factor/confirm", wrong).await;
        assert_eq!(status, 400, "{body}");
    }
    assert_eq!(sign_in(&server, &owner.password, None).await.0, 200);
    let (_, me) = owner.get("/me").await;
    assert_eq!(me["twoFactor"], false, "{me}");
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_needs_a_code_that_was_not_used_before() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    let (secret, codes) = turned_on(&server, owner).await;
    assert_eq!(codes.len(), 10);
    let (_, me) = owner.get("/me").await;
    assert_eq!(
        (&me["twoFactor"], &me["recoveryLeft"]),
        (&json!(true), &json!(10))
    );
    let password = owner.password.clone();

    assert!(asks_for_a_code(&sign_in(&server, &password, None).await));
    // The code that turned it on is spent.
    let spent = code(&server, &secret);
    assert!(asks_for_a_code(
        &sign_in(&server, &password, Some(&spent)).await
    ));

    server.clock.advance(Duration::from_secs(60));
    let now = server.clock.now();
    // Two steps off is too far.
    for late in [now - 90 * 1000, now + 90 * 1000] {
        let typed = two_factor_code(&secret, late);
        assert!(asks_for_a_code(
            &sign_in(&server, &password, Some(&typed)).await
        ));
    }
    server.clock.advance(Duration::from_secs(20));
    let typed = code(&server, &secret);
    let spaced = format!("{} {}", &typed[..3], &typed[3..]);
    let (status, body) = sign_in(&server, &password, Some(&spaced)).await;
    assert_eq!(status, 200, "{body}");
    assert!(asks_for_a_code(
        &sign_in(&server, &password, Some(&typed)).await
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recovery_code_gets_in_once_and_guessing_is_slowed() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    let (_, codes) = turned_on(&server, owner).await;
    let password = owner.password.clone();
    let typed = codes[0].to_lowercase().replace('-', " ");
    let (status, body) = sign_in(&server, &password, Some(&typed)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["me"]["recoveryLeft"], 9);
    assert!(asks_for_a_code(
        &sign_in(&server, &password, Some(&codes[0])).await
    ));

    let mut slowed = false;
    for _ in 0..8 {
        let answer = sign_in(&server, &password, Some("AAAA-BBBB-CCCC-DDDD")).await;
        slowed |= answer.0 == 429;
    }
    assert!(slowed, "wrong codes were never slowed down");
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_it_off_and_new_codes_take_the_password_and_a_code() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    let (_, codes) = turned_on(&server, owner).await;
    let password = owner.password.clone();

    let no_password = json!({ "password": "not it at all, sorry", "code": codes[0] });
    let (status, _) = owner
        .call("POST", "/me/second-factor/off", no_password)
        .await;
    assert_eq!(status, 400);
    let no_code = json!({ "password": password, "code": "AAAA-BBBB-CCCC-DDDD" });
    let (status, _) = owner.call("POST", "/me/second-factor/off", no_code).await;
    assert_ne!(status, 200);

    let both = json!({ "password": password, "code": codes[0] });
    let (status, fresh) = owner.call("POST", "/me/recovery-codes", both).await;
    assert_eq!(status, 200, "{fresh}");
    // The old codes stop working as soon as new ones are made.
    assert!(asks_for_a_code(
        &sign_in(&server, &password, Some(&codes[1])).await
    ));

    let both = json!({ "password": password, "code": fresh["codes"][0] });
    let (status, body) = owner.call("POST", "/me/second-factor/off", both).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(sign_in(&server, &password, None).await.0, 200);
    let (_, log) = owner.get("/audit?limit=50").await;
    for act in ["twoFactor.on", "twoFactor.codes", "twoFactor.off"] {
        assert!(log.to_string().contains(act), "no {act} in {log}");
    }
    assert!(!log.to_string().contains(&codes[0]));
}

#[tokio::test(flavor = "multi_thread")]
async fn knowing_the_password_does_not_buy_free_guesses_at_the_code() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    let (_, codes) = turned_on(&server, owner).await;
    let guess = json!({ "password": owner.password, "code": "AAAA-BBBB-CCCC-DDDD" });
    for path in ["/me/second-factor/off", "/me/recovery-codes"] {
        let mut slowed = false;
        for _ in 0..8 {
            // Entering the right password in between must not start the count again.
            confirmed(owner).await;
            slowed |= owner.call("POST", path, guess.clone()).await.0 == 429;
        }
        assert!(slowed, "wrong codes at {path} were never slowed down");
        server.clock.advance(Duration::from_secs(16 * 60));
    }
    let mut slowed = false;
    for _ in 0..8 {
        confirmed(owner).await;
        let answer = sign_in(&server, &owner.password, Some("AAAA-BBBB-CCCC-DDDD")).await;
        slowed |= answer.0 == 429;
    }
    assert!(slowed, "wrong codes at sign-in were never slowed down");
    server.clock.advance(Duration::from_secs(61));
    let (status, body) = sign_in(&server, &owner.password, Some(&codes[0])).await;
    assert_eq!(status, 200, "{body}");
}

#[test]
fn the_server_machine_can_turn_it_off_for_someone_locked_out() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    set_up(&data, PASSWORD);
    let plain = run(&data, &["reset-password", "an"], "");
    assert!(
        !text(&plain.stdout).contains("Two-factor"),
        "{}",
        text(&plain.stdout)
    );
    // Turning it on goes through a running server, covered above; here only that the flag is taken
    // and says nothing when there was nothing to turn off.
    let asked = run(&data, &["reset-password", "an", "--also-2fa"], "");
    assert!(asked.status.success(), "{}", text(&asked.stderr));
    assert!(
        !text(&asked.stdout).contains("Two-factor"),
        "{}",
        text(&asked.stdout)
    );
}
