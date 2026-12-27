//! Câu hỏi treo chờ tin.

use std::time::{Duration, Instant};

use s1post_server::testing::{Person, TestServer};
use serde_json::{Value, json};
use tokio::{task::JoinHandle, time::timeout};

use crate::support::{push, request_op};

/// Treo một câu hỏi với dấu hiện tại.
fn waiting(who: &Person, tag: &Value, wait: u64) -> JoinHandle<(u16, Value)> {
    let who = who.clone();
    let path = format!("/changes?tag={}&wait={wait}", tag.as_str().unwrap());
    tokio::spawn(async move { who.get(&path).await })
}

/// Chờ tới khi server đang giữ đủ `count` câu hỏi, chứ không đoán bằng thời gian.
async fn held(server: &TestServer, count: usize) {
    let all = async {
        while server.app().changes.waiting() < count {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(Duration::from_secs(30), all)
        .await
        .expect("server không nhận đủ câu hỏi");
}

async fn now(who: &Person) -> Value {
    let (status, body) = who.get("/changes").await;
    assert_eq!(status, 200, "{body}");
    body
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_wakes_only_those_who_can_see_it() {
    let server = TestServer::start().await;
    let an = server.owner.clone();
    let new = json!({ "name": "Riêng", "id": "w-2" });
    assert_eq!(an.call("POST", "/workspaces", new).await.0, 200);
    let linh = server.person("linh", Some("viewer")).await;
    let first = now(&linh).await;
    assert_eq!(first["workspaces"][0]["id"], "w-1");
    assert_eq!(first["workspaces"].as_array().unwrap().len(), 1);
    // Cùng dấu, hết giờ chờ thì trả đúng dấu cũ.
    let quiet = waiting(&linh, &first["tag"], 1).await.unwrap().1;
    assert_eq!(quiet["tag"], first["tag"]);

    let asking = waiting(&linh, &first["tag"], 20);
    held(&server, 1).await;
    let other = json!({ "id": "p2", "epoch": crate::support::epoch(&server, &an).await,
                        "ops": [request_op("c9", None, "ở chỗ khác")] });
    assert_eq!(an.call("POST", "/workspaces/w-2/push", other).await.0, 200);
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(
        !asking.is_finished(),
        "việc ở workspace khác không đánh thức"
    );
    let started = Instant::now();
    push(&server, &an, vec![request_op("c1", None, "mới")]).await;
    let (status, news) = timeout(Duration::from_secs(5), asking)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, 200);
    assert_ne!(news["tag"], first["tag"]);
    assert!(news["workspaces"][0]["seq"].as_i64() > first["workspaces"][0]["seq"].as_i64());
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_key_stops_waiting_at_once_and_so_does_everyone_on_shutdown() {
    let mut server = TestServer::start().await;
    let linh = server.person("linh", Some("viewer")).await;
    let tag = now(&linh).await["tag"].clone();
    let asking = waiting(&linh, &tag, 25);
    held(&server, 1).await;
    let (_, sessions) = linh.get("/sessions").await;
    let id = sessions[0]["id"].as_str().unwrap();
    let (status, _) = linh
        .call("DELETE", &format!("/sessions/{id}"), Value::Null)
        .await;
    assert_eq!(status, 200);
    let started = Instant::now();
    let (status, _) = timeout(Duration::from_secs(5), asking)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, 401);
    assert!(started.elapsed() < Duration::from_secs(1));

    let an = server.owner.clone();
    let tag = now(&an).await["tag"].clone();
    let asking = waiting(&an, &tag, 25);
    held(&server, 1).await;
    let started = Instant::now();
    server.stop().await;
    let (status, body) = asking.await.unwrap();
    assert_eq!((status, &body["tag"]), (200, &tag));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_hundred_machines_wait_and_all_hear_of_one_change() {
    let server = TestServer::start().await;
    let an = server.owner.clone();
    let tag = now(&an).await["tag"].clone();
    // Hàng chờ kết nối của macOS chỉ 128 chỗ, nên nối từng đợt như máy khách thật tự giãn ra.
    let mut asking = vec![];
    for _ in 0..4 {
        asking.extend((0..50).map(|_| waiting(&an, &tag, 25)));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    held(&server, 200).await;
    assert!(asking.iter().all(|one| !one.is_finished()));
    let started = Instant::now();
    push(&server, &an, vec![request_op("c1", None, "tin mới")]).await;
    for one in asking {
        let (status, body) = timeout(Duration::from_secs(20), one)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(status, 200, "{body}");
        assert_ne!(body["tag"], tag);
    }
    println!("200 máy nghe tin sau {:?}", started.elapsed());
}
