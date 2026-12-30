//! What the owner does from the app: status, settings and backups over the network.

use std::time::Duration;

use apivo_server::{
    data::clean::clean,
    ops::{
        check,
        disk::{Disk, Space},
    },
    testing::{Person, TestServer},
};
use serde_json::{Value, json};

use crate::{
    support::{confirmed, key, push, request_op},
    sync::pull_all,
};

async fn edited(server: &TestServer, times: usize) {
    let ops = vec![request_op("c1", None, "Orders")];
    assert_eq!(push(server, &server.owner, ops).await.0, 200);
    for n in 0..times {
        renamed(server, &format!("Orders {n}")).await;
    }
}

async fn renamed(server: &TestServer, name: &str) {
    let items = pull_all(server, &server.owner).await;
    let mut op = request_op("c1", None, name);
    let now = items
        .iter()
        .find(|news| news["item"]["id"] == "c1")
        .unwrap();
    op["baseContent"] = now["item"]["contentRev"].clone();
    op.as_object_mut().unwrap().remove("place");
    let (status, body) = push(server, &server.owner, vec![op]).await;
    assert_eq!(status, 200, "{body}");
    assert!(body["ops"][0]["done"].is_object(), "{body}");
}

/// How many earlier versions, deleted items and deleted workspaces there are, as `wouldForget`
/// counts them.
async fn forgettable(server: &TestServer) -> [i64; 3] {
    server
        .write(|tx| {
            let count = |of: &str| {
                let sql = format!("SELECT count(*) FROM {of}");
                tx.db.query_row(&sql, [], |r| r.get(0))
            };
            Ok([
                count("item_version")?,
                count("item WHERE deleted = 1")?,
                count("workspace WHERE removed_at IS NOT NULL")?,
            ])
        })
        .await
}

fn deletion(id: &str, item: &Value) -> Value {
    json!({
        "id": id, "kind": item["kind"], "delete": true,
        "baseContent": item["contentRev"], "basePlace": item["placeRev"],
    })
}

/// A collection with a request, both deleted, and a deleted collection whose request was brought
/// back by nobody and is still asked about.
async fn deleted(server: &TestServer) {
    let ops = vec![
        request_op("c2", None, "Gone"),
        request_op("r2", Some("c2"), "Gone too"),
        request_op("c3", None, "Asked about"),
        request_op("r3", Some("c3"), "Which name?"),
    ];
    assert_eq!(push(server, &server.owner, ops).await.0, 200);
    server
        .write(|tx| {
            tx.db.execute(
                "INSERT INTO question (workspace, id, team, owner, item, fields, mine, theirs, seq)
                 SELECT workspace, 'q', team, owner, id, '[]', '{}', '{}', 1 FROM item WHERE id = 'r3'",
                [],
            )?;
            Ok(())
        })
        .await;
    let items = pull_all(server, &server.owner).await;
    for id in ["r2", "c2", "r3", "c3"] {
        let news = items.iter().find(|news| news["item"]["id"] == id).unwrap();
        let (status, body) = push(server, &server.owner, vec![deletion(id, &news["item"])]).await;
        assert!(
            status == 200 && body["ops"][0]["done"].is_object(),
            "{id}: {body}"
        );
    }
    let owner = confirmed(&server.owner).await;
    let new = json!({ "name": "Old", "id": "w-old" });
    assert_eq!(owner.call("POST", "/workspaces", new).await.0, 200);
    let (status, body) = owner.call("DELETE", "/workspaces/w-old", json!({})).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_owner_sees_how_the_server_is_doing() {
    let server = TestServer::start().await;
    let (status, found) = server.owner.get("/server/status").await;
    assert_eq!(status, 200, "{found}");
    assert_eq!(found["version"], env!("CARGO_PKG_VERSION"));
    assert!(found["runningFor"].is_number() && found["dataBytes"].as_i64() > Some(0));
    assert_eq!(
        (&found["people"], &found["workspaces"]),
        (&json!(1), &json!(1))
    );
    let ids: Vec<&str> = found["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&"database") && ids.contains(&"backup"),
        "{ids:?}"
    );

    let admin = server.person("linh", Some("admin")).await;
    server
        .write({
            let account = admin.account.clone();
            let team = server.team.clone();
            move |tx| {
                tx.db.execute(
                    "INSERT INTO role_grant (holder, scope, place, role, owner, at)
                     VALUES (?1, 'team', ?2, 'teamManager', ?1, ?3)",
                    (&account, &team, tx.now),
                )?;
                Ok(())
            }
        })
        .await;
    for path in ["/server/status", "/server/settings"] {
        let (status, body) = admin.get(path).await;
        assert!(status == 403 || status == 404, "{path}: {status} {body}");
        assert_eq!(server.anonymous().get(path).await.0, 401);
    }
    let (status, _) = admin.call("POST", "/server/backup", json!({})).await;
    assert!(status == 403 || status == 404, "{status}");
    let reply = confirmed(&admin)
        .await
        .send("GET", "/api/v1/server/backup", vec![])
        .await;
    assert!(
        reply.status == 403 || reply.status == 404,
        "{}",
        reply.status
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_is_made_once_an_hour_and_downloaded_in_parts() {
    let server = TestServer::start().await;
    edited(&server, 1).await;
    let owner = &server.owner;
    let (status, made) = owner.call("POST", "/server/backup", json!({})).await;
    assert_eq!(status, 200, "{made}");
    let (status, again) = owner.call("POST", "/server/backup", json!({})).await;
    assert_eq!(status, 429, "{again}");

    // Taking all of the data away asks for the password again.
    let (status, body) = owner.get("/server/backup").await;
    assert_eq!(
        body["error"]["detail"]["need"], "password",
        "{status} {body}"
    );
    let (pipeline, _) = key(owner, json!({ "acts": "backup" })).await;
    let whole = pipeline.send("GET", "/api/v1/server/backup", vec![]).await;
    assert_eq!(whole.status, 200);
    assert_eq!(whole.body.len() as i64, made["bytes"].as_i64().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("got.apivobackup");
    std::fs::write(&file, &whole.body).unwrap();
    check::check(&file, Some(&server.recovery)).unwrap();

    let half = whole.body.len() / 2;
    let name = made["name"].as_str().unwrap();
    let range = format!("bytes={half}-");
    let bearer = format!("Bearer {}", pipeline.token);
    let rest = pipeline
        .client
        .send(
            "GET",
            &format!("/api/v1/server/backup?name={name}"),
            &[("authorization", &bearer), ("range", &range)],
            vec![],
        )
        .await
        .unwrap();
    assert_eq!(rest.status, 206);
    assert_eq!(rest.body, whole.body[half..]);
    // One piece of it, the way the app takes a file too large to hold at once.
    let piece = pipeline
        .client
        .send(
            "GET",
            &format!("/api/v1/server/backup?name={name}"),
            &[("authorization", &bearer), ("range", "bytes=10-19")],
            vec![],
        )
        .await
        .unwrap();
    assert_eq!(piece.status, 206);
    assert_eq!(piece.body, whole.body[10..20]);
    let range = piece.headers.get("content-range").unwrap();
    assert_eq!(range, &format!("bytes 10-19/{}", whole.body.len()));
    let at = piece.headers.get("x-apivo-backup-at").unwrap();
    assert!(at.to_str().unwrap().parse::<i64>().is_ok(), "{at:?}");

    // Good for this and nothing else.
    for path in [
        "/server/status",
        "/workspaces/w-1/chain",
        "/members",
        "/audit",
    ] {
        let (status, body) = pipeline.get(path).await;
        assert!(status == 403 || status == 404, "{path}: {status} {body}");
    }
    let (_, found) = owner.get("/server/status").await;
    assert!(found["backups"]["leftAt"].is_number(), "{found}");
    let (_, audit) = owner.get("/audit").await;
    let audit = audit.to_string();
    assert!(
        audit.contains("backup.make") && audit.contains("backup.download"),
        "{audit}"
    );

    server.clock.advance(Duration::from_secs(3601));
    let (status, later) = owner.call("POST", "/server/backup", json!({})).await;
    assert_eq!(status, 200, "{later}");
}

#[tokio::test(flavor = "multi_thread")]
async fn retention_changed_in_the_app_is_said_first_then_obeyed() {
    let mut server = TestServer::start().await;
    edited(&server, 3).await;
    deleted(&server).await;
    let owner = &server.owner;
    let (_, found) = owner.get("/server/settings").await;
    assert_eq!(found["history"], json!({ "days": 90, "from": "default" }));

    server.clock.advance(Duration::from_secs(10 * 24 * 3600));
    renamed(&server, "Ten days on").await;
    server.clock.advance(Duration::from_secs(10 * 24 * 3600));
    renamed(&server, "Twenty days on").await;
    let before = forgettable(&server).await;
    let ask = json!({ "history": 5, "dryRun": true });
    let (status, would) = server.owner.call("PATCH", "/server/settings", ask).await;
    assert_eq!(status, 200, "{would}");
    let count = |of: &str| would["wouldForget"][of].as_i64().unwrap();
    let gone = [count("versions"), count("items"), count("workspaces")];
    // r3 is still asked about and c3 is where it was, so both stay.
    assert!(gone[0] > 0 && gone[1..] == [2, 1], "{would}");
    assert_eq!(would["history"]["days"], 90, "nothing changed yet");
    assert_eq!(forgettable(&server).await, before);

    // It cannot be undone, so a session left open is not enough. A longer time is.
    for sooner in [json!({ "history": 5 }), json!({ "audit": 30 })] {
        let (_, body) = server.owner.call("PATCH", "/server/settings", sooner).await;
        assert_eq!(body["error"]["detail"]["need"], "password", "{body}");
    }
    let longer = json!({ "history": 120, "audit": 181 });
    let (status, body) = server.owner.call("PATCH", "/server/settings", longer).await;
    assert_eq!(status, 200, "{body}");
    confirmed(&server.owner).await;
    let wanted = json!({ "history": 5, "audit": 30 });
    let (status, now) = server.owner.call("PATCH", "/server/settings", wanted).await;
    assert_eq!(status, 200, "{now}");
    assert_eq!(now["history"], json!({ "days": 5, "from": "app" }));
    // It survives a restart and the next cleanup removes what was announced.
    server.restart().await;
    let keep = server.app().in_force().keep;
    assert_eq!((keep.history, keep.audit), (5, 30));
    clean(&server.app().store, keep.into()).await.unwrap();
    let after = forgettable(&server).await;
    assert_eq!([0, 1, 2].map(|n| before[n] - after[n]), gone);

    for wrong in [
        json!({ "history": 0 }),
        json!({ "audit": 100000 }),
        json!({ "history": i64::MIN, "dryRun": true }),
        json!({ "sessionIdle": 50, "sessionMax": 10 }),
        json!({ "listen": "0.0.0.0:1" }),
    ] {
        let (status, body) = server.owner.call("PATCH", "/server/settings", wrong).await;
        assert_eq!(status, 400, "{body}");
    }
    let (pipeline, _) = key(&server.owner, json!({ "acts": "write" })).await;
    let (status, _) = pipeline
        .call("PATCH", "/server/settings", json!({ "history": 400 }))
        .await;
    assert!(status == 403 || status == 404, "{status}");
}

async fn low(who: &Person) -> Value {
    who.get("/me").await.1["lowDisk"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_in_person_is_told_when_the_disk_runs_low() {
    let mut server = TestServer::start().await;
    assert_eq!(low(&server.owner).await, false);
    server.disk = Disk::answering(|_| {
        Some(Space {
            free: 1 << 30,
            total: 100 << 30,
        })
    });
    server.restart().await;
    assert_eq!(low(&server.owner).await, true);
    let (_, hello) = server.anonymous().get("/hello").await;
    assert!(!hello.to_string().contains("low"), "{hello}");
}
