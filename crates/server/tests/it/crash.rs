//! Kills the server while many machines are pushing: whatever was reported as received must still
//! be there.

use std::{
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};

use s1post_server::testing::Person;
use serde_json::json;
use tokio::sync::watch;

use crate::binary::{serve, set_up, sign_in};

const ROUNDS: u64 = 20;

/// Pushes continuously, recording the IDs of the packs that were answered.
async fn pusher(
    who: Person,
    n: usize,
    acked: Arc<Mutex<Vec<String>>>,
    stop: watch::Receiver<bool>,
) {
    let mut epoch = String::new();
    for round in 0.. {
        if *stop.borrow() {
            return;
        }
        let id = format!("m{n}-{round}");
        // Now and then the content is large enough to go to its own file.
        let size = if round % 5 == 0 { 70_000 } else { 100 };
        let pack = json!({ "id": id, "epoch": epoch, "atomic": true, "ops": [{
            "id": id, "kind": "collection",
            "content": { "kind": "collection", "name": "x".repeat(size) + &id },
            "place": { "parent": null, "order": 1 },
        }] });
        let body = pack.to_string().into_bytes();
        let headers = [("authorization", format!("Bearer {}", who.token))];
        let headers: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let sent = who
            .client
            .send("POST", "/api/v1/workspaces/w-1/push", &headers, body)
            .await;
        let Ok(reply) = sent else {
            tokio::time::sleep(Duration::from_millis(20)).await;
            continue;
        };
        match reply.status {
            200 if reply.json()["ops"][0]["done"].is_object() => {
                acked.lock().unwrap().push(id);
            }
            409 => {
                let path = "/api/v1/workspaces/w-1/chain";
                if let Ok(chain) = who.client.send("GET", path, &headers, vec![]).await {
                    let chain = chain.json();
                    let last = chain.as_array().and_then(|list| list.last());
                    epoch = last
                        .and_then(|one| one["id"].as_str())
                        .unwrap_or_default()
                        .into();
                }
            }
            429 => tokio::time::sleep(Duration::from_millis(50)).await,
            status => panic!("{status} {}", reply.json()),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn nothing_acknowledged_is_lost_when_the_server_is_killed_at_any_moment() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let password = format!("a long enough passphrase {}", std::process::id());
    let address = set_up(&data, &password);

    let serving = serve(&data, address, Stdio::null()).await;
    let an = sign_in(&data, address, &password).await;
    let new = json!({ "name": "Shared", "id": "w-1" });
    assert_eq!(an.call("POST", "/workspaces", new).await.0, 200);
    let mut keys = vec![];
    for _ in 0..4 {
        keys.push(sign_in(&data, address, &password).await);
    }
    drop(serving);

    let acked = Arc::new(Mutex::new(vec![]));
    let (stop, stopped) = watch::channel(false);
    let pushers: Vec<_> = keys
        .into_iter()
        .enumerate()
        .map(|(n, who)| tokio::spawn(pusher(who, n, acked.clone(), stopped.clone())))
        .collect();
    for round in 0..ROUNDS {
        let serving = serve(&data, address, Stdio::null()).await;
        // Kill times are spread from a few milliseconds to almost half a second.
        let pause = 5 + (round * 137 + u64::from(std::process::id())) % 450;
        tokio::time::sleep(Duration::from_millis(pause)).await;
        drop(serving);
    }
    stop.send(true).unwrap();
    for one in pushers {
        one.await.unwrap();
    }

    let db = rusqlite::Connection::open(data.join("server.db")).unwrap();
    let acked = acked.lock().unwrap().clone();
    assert!(acked.len() > 50, "only {} packs were answered", acked.len());
    for id in &acked {
        let size: i64 = db
            .query_row(
                "SELECT b.size FROM item i JOIN blob b ON b.hash = i.blob
                 JOIN push p ON p.workspace = i.workspace AND p.id = i.id
                 WHERE i.id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| panic!("lost {id}"));
        if size >= 64 * 1024 {
            let hash: String = db
                .query_row("SELECT blob FROM item WHERE id = ?1", [id], |r| r.get(0))
                .unwrap();
            let file = data.join("blobs").join(&hash[..2]).join(&hash);
            assert_eq!(std::fs::metadata(file).unwrap().len(), size as u64, "{id}");
        }
    }
    let check: String = db
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(check, "ok");
    let broken = db
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .exists([])
        .unwrap();
    assert!(!broken);
    println!("all {} answered packs survived {ROUNDS} kills", acked.len());
}
