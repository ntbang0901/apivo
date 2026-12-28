//! API keys and the audit log.

use std::time::Duration;

use s1post_server::testing::{Person, TestServer};
use serde_json::{Value, json};

use crate::support::{confirmed, key, push, request_op};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

async fn make(who: &Person, body: Value) -> (u16, Value) {
    who.call("POST", "/keys", body).await
}

fn token(who: &Person, body: &Value) -> Person {
    who.with(body["token"].as_str().unwrap())
}

#[tokio::test]
async fn a_key_is_shown_once_and_lasts_ninety_days_unless_told_otherwise() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let (status, body) = make(&linh, json!({ "name": "Linh's CI" })).await;
    assert_eq!(
        (status, body["error"]["detail"]["need"].as_str()),
        (403, Some("password"))
    );
    confirmed(&linh).await;
    let (status, made) = make(&linh, json!({ "name": "Linh's CI" })).await;
    assert_eq!(status, 200, "{made}");
    let secret = made["token"].as_str().unwrap().to_owned();
    assert!(secret.starts_with("s1k_"));
    assert!(secret.ends_with(made["key"]["hint"].as_str().unwrap()));
    let lasts =
        made["key"]["expiresAt"].as_i64().unwrap() - made["key"]["createdAt"].as_i64().unwrap();
    assert_eq!(lasts, 90 * DAY.as_millis() as i64);
    let (_, list) = linh.get("/keys").await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!(
        !list.to_string().contains(&secret),
        "the token is only shown at creation"
    );

    let (_, forever) = make(&linh, json!({ "name": "forever", "days": null })).await;
    assert!(forever["key"]["expiresAt"].is_null(), "{forever}");
    server.clock.advance(91 * DAY);
    let used = token(&linh, &made);
    assert_eq!(used.get("/me").await.0, 401);
    assert_eq!(token(&linh, &forever).get("/me").await.0, 200);
    let (_, expired) = linh.get("/keys?state=expired").await;
    assert_eq!(expired[0]["name"], "Linh's CI");
    // A confirmation only lasts 10 minutes.
    assert_eq!(make(&linh, json!({ "name": "late" })).await.0, 403);
}

#[tokio::test]
async fn the_team_sets_the_longest_life_and_may_forbid_keys() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    confirmed(&linh).await;
    let rule = |text: &'static str| {
        server.write(move |tx| {
            tx.db.execute("UPDATE team SET policy = ?1", [text])?;
            Ok(())
        })
    };
    rule(r#"{"keyMaxDays": 30}"#).await;
    let (status, body) = make(&linh, json!({ "name": "too long", "days": 31 })).await;
    assert_eq!(
        (status, body["error"]["detail"]["field"].as_str()),
        (400, Some("days"))
    );
    assert_eq!(
        make(&linh, json!({ "name": "forever", "days": null }))
            .await
            .0,
        400
    );
    let (status, made) = make(&linh, json!({ "name": "just right" })).await;
    assert_eq!(status, 200, "{made}");
    rule(r#"{"noKeys": true}"#).await;
    assert_eq!(make(&linh, json!({ "name": "banned" })).await.0, 403);
    let (status, body) = make(&linh, json!({ "name": "odd", "limits": { "new": 1 } })).await;
    assert_eq!(status, 400, "{body}");
}

#[tokio::test]
async fn a_key_is_never_more_than_its_maker_right_now() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let (ci, _) = key(&linh, json!({ "acts": "write" })).await;
    let (status, body) = push(&server, &ci, vec![request_op("c1", None, "Orders")]).await;
    assert_eq!(
        (status, body["ops"][0]["done"].is_object()),
        (200, true),
        "{body}"
    );
    let account = linh.account.clone();
    server
        .write(move |tx| {
            tx.db
                .execute("DELETE FROM role_grant WHERE holder = ?1", [&account])?;
            Ok(())
        })
        .await;
    assert_eq!(ci.get("/workspaces/w-1").await.0, 404);
}

#[tokio::test]
async fn keys_can_be_renamed_switched_off_rotated_and_revoked() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let (ci, id) = key(&linh, json!({ "acts": "read" })).await;
    let path = format!("/keys/{id}");
    let patch = |body: Value| linh.call("PATCH", &path, body);
    let (status, body) = patch(json!({ "name": "Nightly pipeline", "off": true })).await;
    assert_eq!(
        (status, body["name"].as_str(), body["off"].as_bool()),
        (200, Some("Nightly pipeline"), Some(true))
    );
    assert_eq!(ci.get("/me").await.0, 401);
    assert_eq!(patch(json!({ "off": false })).await.0, 200);
    assert_eq!(ci.get("/me").await.0, 200);

    let (status, rotated) = linh
        .call(
            "POST",
            &format!("/keys/{id}/rotate"),
            json!({ "graceHours": 2 }),
        )
        .await;
    assert_eq!(status, 200, "{rotated}");
    assert_eq!(rotated["key"]["limits"]["acts"], "read");
    let fresh = token(&linh, &rotated);
    assert_eq!(
        (ci.get("/me").await.0, fresh.get("/me").await.0),
        (200, 200)
    );
    server.clock.advance(Duration::from_secs(2 * 60 * 60 + 1));
    assert_eq!(
        (ci.get("/me").await.0, fresh.get("/me").await.0),
        (401, 200)
    );

    confirmed(&linh).await;
    let new_id = rotated["key"]["id"].as_str().unwrap();
    let (status, again) = linh
        .call("POST", &format!("/keys/{new_id}/rotate"), json!({}))
        .await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(fresh.get("/me").await.0, 401);
    let last = again["key"]["id"].as_str().unwrap();
    assert_eq!(
        linh.call("DELETE", &format!("/keys/{last}"), Value::Null)
            .await
            .0,
        200
    );
    assert_eq!(token(&linh, &again).get("/me").await.0, 401);
}

#[tokio::test]
async fn a_key_that_manages_keys_only_makes_narrower_ones() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let (boss, boss_id) = key(&linh, json!({ "acts": "write", "keys": true })).await;
    let (plain, _) = key(&linh, json!({ "acts": "read" })).await;
    assert_eq!(plain.get("/keys").await.0, 403);

    let child = |limits: Value| json!({ "name": "con", "limits": limits });
    let (status, made) = make(&boss, child(json!({ "acts": "read" }))).await;
    assert_eq!(status, 200, "{made}");
    for limits in [json!({}), json!({ "acts": "write", "keys": true })] {
        assert_eq!(make(&boss, child(limits.clone())).await.0, 403, "{limits}");
    }
    let (status, _) = make(
        &boss,
        json!({ "name": "long-lived", "limits": { "acts": "read" }, "days": 365 }),
    )
    .await;
    assert_eq!(status, 403);
    // Its own key is as wide as itself, so it cannot rotate itself, but it can revoke itself.
    let rotate = format!("/keys/{boss_id}/rotate");
    assert_eq!(boss.call("POST", &rotate, json!({})).await.0, 403);
    let (status, body) = boss
        .call(
            "POST",
            "/keys/revoke",
            json!({ "all": true, "confirm": "revoke" }),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["revoked"], 3);
    assert_eq!(boss.get("/me").await.0, 401);
}

#[tokio::test]
async fn an_admin_sees_and_revokes_the_keys_of_the_team() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let an = server.owner.clone();
    let (ci, id) = key(&linh, json!({})).await;
    key(&an, json!({})).await;

    // A regular user does not see other people's keys, and to them that ID does not exist.
    let other = server.person("other", Some("editor")).await;
    assert_eq!(other.get("/keys?scope=team").await.0, 403);
    assert_eq!(other.get(&format!("/keys/{id}")).await.0, 404);
    let (status, _) = other
        .call("POST", "/keys/revoke", json!({ "ids": [id] }))
        .await;
    assert_eq!(status, 404);

    let (status, all) = an.get("/keys?scope=team&q=LINH").await;
    assert_eq!(status, 200, "{all}");
    assert_eq!(all.as_array().unwrap().len(), 1);
    assert_eq!(all[0]["accountName"], "linh");
    // Rotating someone else's token would mean holding a key in their name.
    confirmed(&an).await;
    let (status, _) = an
        .call("POST", &format!("/keys/{id}/rotate"), json!({}))
        .await;
    assert_eq!(status, 403);

    server.clock.advance(Duration::from_secs(11 * 60));
    let (status, body) = an.call("DELETE", &format!("/keys/{id}"), Value::Null).await;
    assert_eq!(
        (status, body["error"]["detail"]["need"].as_str()),
        (403, Some("password"))
    );
    let all = json!({ "all": true });
    assert_eq!(an.call("POST", "/keys/revoke", all).await.0, 400);
    confirmed(&an).await;
    let all = json!({ "all": true, "confirm": "revoke" });
    let (status, body) = an.call("POST", "/keys/revoke", all).await;
    assert_eq!((status, body["revoked"].as_i64()), (200, Some(2)), "{body}");
    assert_eq!(ci.get("/me").await.0, 401);
}

#[tokio::test]
async fn the_audit_log_tells_who_did_what_and_groups_what_was_refused() {
    let server = TestServer::start().await;
    let linh = server.person("=linh", Some("viewer")).await;
    let an = server.owner.clone();
    let (ci, _) = key(&linh, json!({})).await;
    for _ in 0..50 {
        let (status, _) = ci.call("DELETE", "/workspaces/w-1", Value::Null).await;
        assert_eq!(status, 403);
    }
    // Refused calls are grouped by minute and written once that minute is over.
    server.clock.advance(Duration::from_secs(120));
    let app = server.app();
    app.denials
        .flush(&app.store.writer, app.clock.now())
        .await
        .unwrap();

    // Without any role on the team, the team's audit log does not exist.
    assert_eq!(linh.get("/audit").await.0, 404);
    let (status, lines) = an.get("/audit").await;
    assert_eq!(status, 200, "{lines}");
    let lines = lines.as_array().unwrap();
    let denied: Vec<&Value> = lines
        .iter()
        .filter(|line| line["allowed"] == false)
        .collect();
    let refused = denied
        .iter()
        .find(|line| line["act"] == "denied /api/v1/workspaces/{ws}")
        .unwrap_or_else(|| panic!("{denied:?}"));
    assert_eq!(refused["times"], 50);
    assert_eq!(refused["actorName"], "=linh");
    assert!(lines.iter().any(|line| line["act"] == "key.create"));
    assert!(lines.iter().any(|line| line["act"] == "workspace.create"));

    let (_, only) = an.get("/audit?act=key.create&limit=1").await;
    assert_eq!(only.as_array().unwrap().len(), 1);
    let reply = an.send("GET", "/api/v1/audit?format=csv", vec![]).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.headers["content-type"], "text/csv; charset=utf-8");
    let csv = String::from_utf8(reply.body).unwrap();
    assert!(csv.starts_with("seq,at,team,actor,actorName"), "{csv}");
    assert!(
        csv.contains("\"'=linh\""),
        "a name starting with = must not become a formula"
    );
    for secret in [&ci.token, &linh.token, &linh.password] {
        assert!(!csv.contains(secret.as_str()));
    }
}

#[tokio::test]
async fn the_owner_of_a_team_sets_how_long_new_keys_may_live() {
    let server = TestServer::start().await;
    let an = server.owner.clone();
    let linh = server.person("linh", Some("editor")).await;
    confirmed(&linh).await;
    let (_, forever) = make(&linh, json!({ "name": "old", "days": null })).await;

    let path = "/team/key-policy";
    assert_eq!(an.get(path).await.1, json!({ "maxDays": null }));
    let (status, _) = linh.call("PATCH", path, json!({ "maxDays": 7 })).await;
    assert_eq!(status, 404);
    // A body missing a field must not be read as "drop the limit", and a huge number cannot be
    // added to a time.
    for wrong in [
        json!({ "maxDays": 0 }),
        json!({}),
        json!({ "maxDays": i64::MAX }),
    ] {
        assert_eq!(an.call("PATCH", path, wrong).await.0, 400);
    }
    let (status, body) = an.call("PATCH", path, json!({ "maxDays": 30 })).await;
    assert_eq!((status, body), (200, json!({ "maxDays": 30 })));
    assert_eq!(
        make(&linh, json!({ "name": "long", "days": 31 })).await.0,
        400
    );
    // Existing keys do not change.
    assert_eq!(token(&linh, &forever).get("/me").await.0, 200);
    let (_, lines) = an.get("/audit?act=team.keyPolicy").await;
    assert_eq!(lines[0]["detail"]["maxDays"], 30);
    assert_eq!(
        an.call("PATCH", path, json!({ "maxDays": null })).await.0,
        200
    );
    assert_eq!(
        make(&linh, json!({ "name": "forever", "days": null }))
            .await
            .0,
        200
    );
}

#[tokio::test]
async fn using_a_key_never_pushes_its_end_back() {
    let server = TestServer::start().await;
    let linh = server.person("linh", Some("editor")).await;
    let (ci, id) = key(&linh, json!({})).await;
    // The first use records the time; an expiry read before the key was rotated must not be written
    // back.
    let credential = id.clone();
    let badge = server
        .write(move |tx| s1post_server::account::badge(tx.db, &credential))
        .await;
    let (status, _) = linh
        .call("POST", &format!("/keys/{id}/rotate"), json!({}))
        .await;
    assert_eq!(status, 200);
    let ip = std::net::IpAddr::from([127, 0, 0, 1]);
    s1post_server::account::session::touch(server.app(), &id, &badge, ip).await;
    assert_eq!(ci.get("/me").await.0, 401);
}

#[tokio::test]
async fn an_export_holds_every_line_and_not_just_one_page() {
    let server = TestServer::start().await;
    let team = server.team.clone();
    server
        .write(move |tx| {
            for n in 0..12_000 {
                tx.db.execute(
                    "INSERT INTO audit (at, team, act, place, allowed, detail)
                     VALUES (?1, ?2, 'thu', '', 1, 'null')",
                    rusqlite::params![tx.now + n, team],
                )?;
            }
            Ok(())
        })
        .await;
    let an = &server.owner;
    let (_, page) = an.get("/audit?act=thu").await;
    assert_eq!(page.as_array().unwrap().len(), 200);
    let reply = an
        .send("GET", "/api/v1/audit?act=thu&format=csv", vec![])
        .await;
    let csv = String::from_utf8(reply.body).unwrap();
    assert_eq!(csv.lines().count(), 12_001);
    let few = an
        .send("GET", "/api/v1/audit?act=thu&format=csv&limit=5", vec![])
        .await;
    assert_eq!(String::from_utf8(few.body).unwrap().lines().count(), 6);
}

#[tokio::test]
async fn what_cannot_be_done_to_a_key_is_said_and_not_pretended() {
    let server = TestServer::start().await;
    let an = &server.owner;
    let (_, id) = key(an, json!({})).await;
    let path = format!("/keys/{id}");
    assert_eq!(an.call("DELETE", &path, Value::Null).await.0, 200);
    // A revoked key does not come back, so it must not be answered as if it had just been enabled.
    let (status, _) = an.call("PATCH", &path, json!({ "off": false })).await;
    assert_eq!(status, 409);
    let (status, body) = an.get("/keys?state=hong").await;
    assert_eq!(
        (status, body["error"]["detail"]["field"].as_str()),
        (400, Some("state"))
    );
}
