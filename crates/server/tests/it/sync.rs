//! Push, pull, workspaces and attached files over the network.

use apivo_server::testing::{Person, TestServer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::{epoch, key, push, request_op};

/// Pulls to the end like a new machine.
pub async fn pull_all(server: &TestServer, who: &Person) -> Vec<Value> {
    let epoch = epoch(server, who).await;
    let (mut view, mut after, mut began) = (String::new(), 0, None);
    let mut items = vec![];
    loop {
        let mut path = format!("/workspaces/w-1/pull?epoch={epoch}&view={view}&after={after}");
        if let Some(began) = began {
            path += &format!("&began={began}");
        }
        let (status, body) = who.get(&path).await;
        if body["error"]["code"] == "resync" {
            view = body["error"]["detail"]["view"].as_str().unwrap().into();
            began = body["error"]["detail"]["seq"].as_i64();
            after = 0;
            items.clear();
            continue;
        }
        assert_eq!(status, 200, "{body}");
        items.extend(body["items"].as_array().unwrap().iter().cloned());
        after = body["next"].as_i64().unwrap();
        if body["more"] == false {
            return items;
        }
    }
}

fn named<'a>(items: &'a [Value], id: &str) -> &'a Value {
    &items
        .iter()
        .find(|news| news["id"] == id)
        .unwrap_or_else(|| panic!("missing {id}: {items:?}"))["item"]
}

#[tokio::test]
async fn two_machines_changing_one_request_the_later_one_is_told_it_is_stale() {
    let server = TestServer::start().await;
    let a = server.person("linh", Some("editor")).await;
    let b = server.person("giang", Some("editor")).await;
    let ops = vec![
        request_op("c1", None, "Orders"),
        request_op("r1", Some("c1"), "Đăng nhập 🔑"),
    ];
    let (status, body) = push(&server, &a, ops).await;
    assert_eq!(status, 200, "{body}");
    let base = body["ops"][1]["done"]["contentRev"].as_i64().unwrap();
    let change = |name: &str| {
        json!({ "id": "r1", "kind": "request", "baseContent": base,
                "content": { "kind": "request", "name": name, "so": 9_007_199_254_740_993_u64 } })
    };
    assert!(push(&server, &a, vec![change("a's")]).await.1["ops"][0]["done"].is_object());
    assert_eq!(
        push(&server, &b, vec![change("b's")]).await.1["ops"][0],
        "stale"
    );
    let items = pull_all(&server, &b).await;
    let r1 = named(&items, "r1");
    assert_eq!(r1["content"]["name"], "a's");
    assert_eq!(r1["by"], "linh");
    // A number larger than 2^53 makes the round trip intact.
    assert_eq!(r1["content"]["so"].to_string(), "9007199254740993");

    let (status, versions) = b.get("/workspaces/w-1/items/r1/versions").await;
    assert_eq!(status, 200);
    assert_eq!(versions.as_array().unwrap().len(), 2);
    let oldest = versions[1]["seq"].as_i64().unwrap();
    let (status, first) = b
        .get(&format!("/workspaces/w-1/items/r1/versions/{oldest}"))
        .await;
    assert_eq!(
        (status, first["content"]["name"].as_str()),
        (200, Some("Đăng nhập 🔑"))
    );
}

#[tokio::test]
async fn a_server_put_back_to_old_data_is_noticed_and_still_answers_what_it_has() {
    let mut server = TestServer::start().await;
    let owner = server.owner.clone();
    push(
        &server,
        &owner,
        vec![request_op("c1", None, "before the copy")],
    )
    .await;
    let before = epoch(&server, &owner).await;
    let backup = server.copy();
    let (_, body) = push(
        &server,
        &owner,
        vec![request_op("r1", Some("c1"), "will be lost")],
    )
    .await;
    let lost_at = body["seq"].as_i64().unwrap();
    server.put_back(backup).await;

    let path = format!("/workspaces/w-1/pull?epoch={before}&after={lost_at}");
    let (status, body) = owner.get(&path).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (409, Some("forked"))
    );
    let (_, chain) = owner.get("/workspaces/w-1/chain").await;
    let last = chain.as_array().unwrap().last().unwrap();
    assert!(last["seq"].as_i64().unwrap() < lost_at + (1 << 32));
    let asked = json!({ "epoch": last["id"], "seq": lost_at, "ids": ["c1", "r1"] });
    let (status, body) = owner.call("POST", "/workspaces/w-1/at", asked).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["items"][0]["item"]["content"]["name"],
        "before the copy"
    );
    assert!(body["items"][1]["item"].is_null(), "{body}");
}

#[tokio::test]
async fn workspaces_are_created_changed_removed_and_brought_back() {
    let server = TestServer::start().await;
    let an = &server.owner;
    let new = json!({ "name": "  Payments  ", "id": "w-2" });
    let (status, made) = an.call("POST", "/workspaces", new.clone()).await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(made["name"], "Payments");
    assert!(made["can"].as_array().unwrap().contains(&json!("settings")));
    let (status, body) = an.call("POST", "/workspaces", new).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (409, Some("conflict"))
    );
    for bad in [json!({ "name": " " }), json!({ "name": "x", "id": "../a" })] {
        assert_eq!(an.call("POST", "/workspaces", bad).await.0, 400);
    }

    // Someone with rights on a single collection may not learn the workspace name.
    push(&server, an, vec![request_op("c1", None, "Public one")]).await;
    let guest = server.person("guest", Some("viewer")).await;
    let account = guest.account.clone();
    server
        .write(move |tx| {
            tx.db
                .execute("DELETE FROM role_grant WHERE holder = ?1", [&account])?;
            tx.db.execute(
                "INSERT INTO role_grant (holder, scope, place, root, role, owner, at)
                 VALUES (?1, 'root', 'w-1', 'c1', 'viewer', ?1, 0)",
                [&account],
            )?;
            Ok(())
        })
        .await;
    let (status, list) = guest.get("/workspaces").await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!(list[0]["name"].is_null(), "{list}");
    assert_eq!(list[0]["items"], 1);
    let (status, body) = guest
        .call("PATCH", "/workspaces/w-1", json!({ "name": "changed" }))
        .await;
    assert_eq!(status, 404, "{body}");

    let change = json!({ "name": "Billing", "audience": "team", "teamRole": "editor" });
    let (status, changed) = an.call("PATCH", "/workspaces/w-2", change).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(
        (changed["name"].as_str(), changed["teamRole"].as_str()),
        (Some("Billing"), Some("editor"))
    );
    assert_eq!(
        an.call("DELETE", "/workspaces/w-2", Value::Null).await.0,
        200
    );
    assert_eq!(an.get("/workspaces/w-2").await.0, 404);
    let (status, back) = an.call("POST", "/workspaces/w-2/restore", json!({})).await;
    assert_eq!((status, back["name"].as_str()), (200, Some("Billing")));
}

#[tokio::test]
async fn someone_who_may_only_look_is_told_who_can_give_the_right() {
    let server = TestServer::start().await;
    let viewer = server.person("xem", Some("viewer")).await;
    let (status, body) = viewer
        .call("PATCH", "/workspaces/w-1", json!({ "name": "changed" }))
        .await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (403, Some("forbidden"))
    );
    assert_eq!(body["error"]["detail"]["askTo"], json!(["An"]), "{body}");

    let (read, _) = key(&server.owner, json!({ "acts": "read" })).await;
    let (status, body) = read
        .call("PATCH", "/workspaces/w-1", json!({ "name": "changed" }))
        .await;
    assert_eq!(status, 403);
    assert!(
        body["error"]["message"].as_str().unwrap().contains("key"),
        "{body}"
    );
}

#[tokio::test]
async fn a_file_is_kept_once_whole_and_read_only_through_an_item_that_uses_it() {
    let server = TestServer::start().await;
    let an = server.owner.clone();
    push(&server, &an, vec![request_op("c1", None, "Image")]).await;
    for size in [10, 200_000] {
        let bytes: Vec<u8> = (0..size).map(|n| (n % 251) as u8).collect();
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let path = format!("/api/v1/workspaces/w-1/blobs/{hash}");
        assert_eq!(an.send("GET", &path, vec![]).await.status, 404);
        let put = format!("{path}?item=c1");
        let wrong = an.send("PUT", &put, b"other".to_vec()).await;
        assert_eq!(
            (
                wrong.status,
                wrong.json()["error"]["detail"]["field"].as_str()
            ),
            (400, Some("sha256"))
        );
        assert_eq!(an.send("PUT", &put, bytes.clone()).await.status, 200);
        assert_eq!(an.send("PUT", &put, bytes.clone()).await.status, 200);
        let got = an.send("GET", &path, vec![]).await;
        assert_eq!((got.status, got.body == bytes), (200, true));
        assert_eq!(got.headers["x-content-type-options"], "nosniff");
        let head = an.send("HEAD", &path, vec![]).await;
        assert_eq!(head.status, 200);
        assert_eq!(head.headers["content-length"], size.to_string().as_str());
        assert!(head.body.is_empty());

        // Knowing the hash without being able to read the item using it is as if there were
        // nothing.
        let stranger = server.person(&format!("la{size}"), None).await;
        assert_eq!(stranger.send("GET", &path, vec![]).await.status, 404);
        assert_eq!(stranger.send("PUT", &put, bytes.clone()).await.status, 404);
        let viewer = server.person(&format!("xem{size}"), Some("viewer")).await;
        assert_eq!(viewer.send("GET", &path, vec![]).await.status, 200);
        assert_eq!(viewer.send("PUT", &put, bytes).await.status, 403);
    }
    let drafts = std::fs::read_dir(server.data().join("blobs/tmp"))
        .unwrap()
        .count();
    assert_eq!(drafts, 0, "no unfinished file is left");
}

#[tokio::test]
async fn a_file_over_the_limit_is_refused() {
    let server = TestServer::start_with(|config| config.limits.blob = 1000, false).await;
    let an = server.owner.clone();
    push(&server, &an, vec![request_op("c1", None, "Image")]).await;
    let path = format!("/api/v1/workspaces/w-1/blobs/{}?item=c1", "0".repeat(64));
    let reply = an.send("PUT", &path, vec![1; 5000]).await;
    assert_eq!(reply.status, 413);
}

#[tokio::test]
async fn a_pack_that_cannot_be_read_says_so_without_writing_anything() {
    let server = TestServer::start().await;
    let an = &server.owner;
    let reply = an
        .send(
            "POST",
            "/api/v1/workspaces/w-1/push",
            b"{\"id\":1}".to_vec(),
        )
        .await;
    assert_eq!(
        (reply.status, reply.json()["error"]["code"].as_str()),
        (400, Some("invalid"))
    );
    let (status, body) = an
        .call(
            "POST",
            "/workspaces/w-1/push",
            json!({ "id": "p", "epoch": "old" }),
        )
        .await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (409, Some("forked"))
    );
}

#[tokio::test]
async fn calling_too_often_is_answered_with_when_to_come_back() {
    let server = TestServer::start_with(|_| {}, true).await;
    let an = &server.owner;
    // A burst of 100 calls plus 20 a second runs out before 1,000 calls however busy the machine
    // is.
    let mut refused = None;
    for _ in 0..1000 {
        let reply = an.send("GET", "/api/v1/me", vec![]).await;
        if reply.status != 200 {
            refused = Some(reply);
            break;
        }
    }
    let refused = refused.expect("some call must be refused");
    assert_eq!(refused.status, 429);
    assert!(refused.headers.contains_key("retry-after"));
    // After waiting a second, calls work again.
    server.clock.advance(std::time::Duration::from_secs(1));
    assert_eq!(an.get("/me").await.0, 200);
}

#[tokio::test]
async fn pushes_are_counted_for_the_team_and_rights_are_named_as_the_app_reads_them() {
    let server = TestServer::start().await;
    push(&server, &server.owner, vec![request_op("c1", None, "a")]).await;
    // A pack resent because no answer was heard still counts as one call.
    let pack = json!({ "id": "resent", "epoch": epoch(&server, &server.owner).await,
        "ops": [request_op("c2", None, "b")] });
    for _ in 0..2 {
        let (status, _) = server
            .owner
            .call("POST", "/workspaces/w-1/push", pack.clone())
            .await;
        assert_eq!(status, 200);
    }
    let counted: i64 = server
        .app()
        .store
        .runs
        .run(|tx| {
            Ok(tx.db.query_row(
                "SELECT sum(count) FROM usage WHERE meter = 'push'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(counted, 2);
    let (_, workspace) = server.owner.get("/workspaces/w-1").await;
    let can = workspace["can"].as_array().unwrap();
    for act in ["see", "edit", "teamMembers", "createWorkspace"] {
        assert!(can.contains(&json!(act)), "{act}: {can:?}");
    }
}
