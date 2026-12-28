//! Signing in, sessions, passwords.

use std::time::{Duration, Instant};

use s1post_server::{
    command,
    testing::{Person, TestServer},
};
use serde_json::{Value, json};

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

async fn login(server: &TestServer, name: &str, password: &str, stay: bool) -> (u16, Value) {
    let body = json!({ "login": name, "password": password, "client": "cli", "name": "máy của Linh 🖥", "stay": stay });
    server.anonymous().call("POST", "/login", body).await
}

async fn signed_in(server: &TestServer, who: &Person, stay: bool) -> Person {
    let (status, body) = login(server, &who.login, &who.password, stay).await;
    assert_eq!(status, 200, "{body}");
    who.with(body["token"].as_str().unwrap())
}

#[tokio::test]
async fn signing_in_tells_who_you_are() {
    let server = TestServer::start().await;
    let linh = server.person("Linh", Some("editor")).await;
    // Login names are not case sensitive.
    let (status, body) = login(&server, "  LINH ", &linh.password, false).await;
    assert_eq!(status, 200, "{body}");
    assert!(body["token"].as_str().unwrap().starts_with("s1s_"));
    assert_eq!(body["me"]["account"]["name"], "Linh");
    assert_eq!(body["me"]["team"]["name"], "Team");
    assert_eq!(body["me"]["roles"][0]["role"], "editor");
    assert_eq!(body["me"]["key"]["kind"], "session");

    let session = linh.with(body["token"].as_str().unwrap());
    let (status, me) = session.get("/me").await;
    assert_eq!(status, 200);
    assert_eq!(me["key"]["name"], "máy của Linh 🖥");
    let (_, sessions) = session.get("/sessions").await;
    let current: Vec<&Value> = sessions
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["current"] == true)
        .collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0]["client"], "cli");
    assert_eq!(current[0]["usedIp"], "127.0.0.1");
}

#[tokio::test]
async fn a_short_session_ends_after_twelve_hours_and_a_kept_one_after_thirty_idle_days() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let short = signed_in(&server, &linh, false).await;
    let kept = signed_in(&server, &linh, true).await;
    server.clock.advance(11 * HOUR);
    assert_eq!(short.get("/me").await.0, 200);
    server.clock.advance(2 * HOUR);
    assert_eq!(short.get("/me").await.0, 401);
    // Regular use pushes out the expiry of a kept session, up to a ceiling of 180 days.
    for _ in 0..6 {
        server.clock.advance(29 * DAY);
        assert_eq!(kept.get("/me").await.0, 200);
    }
    server.clock.advance(7 * DAY);
    assert_eq!(kept.get("/me").await.0, 401);

    let idle = signed_in(&server, &linh, true).await;
    server.clock.advance(31 * DAY);
    assert_eq!(idle.get("/me").await.0, 401);
}

#[tokio::test]
async fn sessions_can_be_signed_out_one_by_one_or_all_others() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let first = signed_in(&server, &linh, true).await;
    let second = signed_in(&server, &linh, true).await;
    let (_, me) = first.get("/me").await;
    let first_id = me["key"]["id"].as_str().unwrap();

    let (status, _) = second
        .call("DELETE", &format!("/sessions/{first_id}"), Value::Null)
        .await;
    assert_eq!(status, 200);
    assert_eq!(first.get("/me").await.0, 401);

    let third = signed_in(&server, &linh, false).await;
    let (status, body) = second
        .call("POST", "/sessions/revoke-others", json!({}))
        .await;
    // The test session of `person` and the third session.
    assert_eq!((status, body["revoked"].as_i64()), (200, Some(2)), "{body}");
    assert_eq!(third.get("/me").await.0, 401);
    assert_eq!(second.get("/me").await.0, 200);
    assert_eq!(second.call("POST", "/logout", json!({})).await.0, 200);
    assert_eq!(second.get("/me").await.0, 401);
}

#[tokio::test]
async fn changing_the_password_signs_other_machines_out_and_says_keys_stay() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let other = signed_in(&server, &linh, true).await;
    let (key, _) = crate::support::key(&linh, json!({})).await;
    let new = format!("{}-new", linh.password);

    let wrong = json!({ "old": "not this one", "new": new });
    let (status, body) = linh.call("POST", "/me/password", wrong).await;
    assert_eq!(
        (status, body["error"]["detail"]["field"].as_str()),
        (400, Some("old"))
    );
    let short = json!({ "old": linh.password, "new": "short" });
    let (status, body) = linh.call("POST", "/me/password", short).await;
    assert_eq!(
        (status, body["error"]["detail"]["field"].as_str()),
        (400, Some("new"))
    );
    // An API key cannot change the password, or a leaked CI key would cost the account.
    let change = json!({ "old": linh.password, "new": new });
    assert_eq!(
        key.call("POST", "/me/password", change.clone()).await.0,
        403
    );

    let (status, body) = linh.call("POST", "/me/password", change).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["keptKeys"], 1);
    assert!(
        body["message"].as_str().unwrap().contains("API keys"),
        "{body}"
    );
    assert_eq!(other.get("/me").await.0, 401);
    assert_eq!(linh.get("/me").await.0, 200);
    assert_eq!(key.get("/me").await.0, 200);
    assert_eq!(login(&server, "linh", &linh.password, false).await.0, 401);
    assert_eq!(login(&server, "linh", &new, false).await.0, 200);
}

#[tokio::test]
async fn five_wrong_passwords_make_the_right_one_wait() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    for _ in 0..5 {
        let (status, body) = login(&server, "linh", "just a wild guess", false).await;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (401, Some("unauthorized"))
        );
    }
    let reply = server
        .anonymous()
        .send(
            "POST",
            "/api/v1/login",
            json!({ "login": "linh", "password": linh.password })
                .to_string()
                .into_bytes(),
        )
        .await;
    assert_eq!(reply.status, 429);
    assert_eq!(reply.headers["retry-after"], "1");
    server.clock.advance(Duration::from_secs(1));
    assert_eq!(login(&server, "linh", &linh.password, false).await.0, 200);
}

#[tokio::test]
async fn an_unknown_name_answers_like_a_wrong_password() {
    let server = TestServer::start().await;
    server.person("linh", Some("editor")).await;
    let timed = async |name: &str| {
        let started = Instant::now();
        let (status, body) = login(&server, name, "just a wild guess", false).await;
        (status, body["error"]["message"].clone(), started.elapsed())
    };
    // The first try with an unknown name still has to build the dummy hash.
    timed("nobody").await;
    let known = timed("linh").await;
    let unknown = timed("nobody-at-all").await;
    assert_eq!((known.0, &known.1), (unknown.0, &unknown.1));
    assert!(
        unknown.2 * 4 > known.2 && known.2 * 4 > unknown.2,
        "real name {:?}, unknown name {:?}",
        known.2,
        unknown.2
    );
}

#[tokio::test]
async fn a_locked_account_or_one_with_two_steps_does_not_get_in_by_password() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let account = linh.account.clone();
    server
        .write(move |tx| {
            tx.db.execute(
                "INSERT INTO second_factor (account, kind, id, sealed, on_at) VALUES (?1, 'totp', 1, x'00', 1)",
                [&account],
            )?;
            Ok(())
        })
        .await;
    let (status, body) = login(&server, "linh", &linh.password, false).await;
    assert_eq!(
        (status, body["error"]["detail"]["need"].as_str()),
        (403, Some("code"))
    );
    let account = linh.account.clone();
    server
        .write(move |tx| {
            tx.db.execute(
                "UPDATE account SET state = 'locked' WHERE id = ?1",
                [&account],
            )?;
            Ok(())
        })
        .await;
    assert_eq!(login(&server, "linh", &linh.password, false).await.0, 401);
    assert_eq!(linh.get("/me").await.0, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reset_link_works_once_and_signs_everyone_out() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let account = linh.account.clone();
    let code = server
        .write(move |tx| s1post_server::account::login::issue_reset(tx.db, tx.now, &account))
        .await;
    assert!(code.starts_with("s1p_"));
    // A password reset code is not a key that can make calls.
    assert_eq!(linh.with(&code).get("/me").await.0, 401);
    let new = format!("{}-new", linh.password);
    let reset = json!({ "token": code, "password": new });
    let nobody = server.anonymous();
    let (status, body) = nobody.call("POST", "/password/reset", reset.clone()).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(linh.get("/me").await.0, 401);
    assert_eq!(nobody.call("POST", "/password/reset", reset).await.0, 400);
    assert_eq!(login(&server, "linh", &new, false).await.0, 200);

    // The code expires after an hour.
    let account = linh.account.clone();
    let code = server
        .write(move |tx| s1post_server::account::login::issue_reset(tx.db, tx.now, &account))
        .await;
    server.clock.advance(HOUR + Duration::from_secs(1));
    let late = json!({ "token": code, "password": new });
    assert_eq!(nobody.call("POST", "/password/reset", late).await.0, 400);
    assert!(command::is_set_up(server.data()).unwrap());
}

#[tokio::test]
async fn a_name_with_marks_signs_in_however_the_marks_were_typed() {
    let server = TestServer::start().await;
    let hang = server.person("Hằng", Some("editor")).await;
    // The same accented letter, typed as one character or as the letter a followed by two separate
    // marks.
    for name in ["h\u{1eb1}ng", "ha\u{306}\u{300}ng"] {
        let (status, body) = login(&server, name, &hang.password, false).await;
        assert_eq!(status, 200, "{body}");
    }
}

#[tokio::test]
async fn a_machine_name_that_is_too_long_is_not_blamed_on_the_password() {
    let server = TestServer::start().await;
    let an = &server.owner;
    let body = json!({ "login": an.login, "password": an.password, "name": "box".repeat(100) });
    let (status, body) = server.anonymous().call("POST", "/login", body).await;
    assert_eq!(
        (status, body["error"]["detail"]["field"].as_str()),
        (400, Some("name"))
    );
}
