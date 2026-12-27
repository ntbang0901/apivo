//! File của monitor: hỏng, đặt tên tay, xóa rồi lấy lại.

use std::fs;

use serde_json::{Value, json};

use crate::support::Bench;

async fn listed(bench: &Bench, id: &str) -> Value {
    let list = bench.call("monitor.list", json!({})).await;
    let found = list.as_array().unwrap().iter();
    found
        .into_iter()
        .find(|one| one["id"] == id)
        .cloned()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_monitor_returns_to_the_file_it_was_in() {
    let bench = Bench::new().await;
    let dir = bench.root().join("monitors");
    fs::create_dir_all(&dir).unwrap();
    let broken = "id: hong\nname: [chưa đóng\n";
    let by_hand = "id: tay\nname: Đơn hàng ban đêm\ntargets: [x]\n";
    fs::write(dir.join("dở dang.yaml"), broken).unwrap();
    fs::write(dir.join("dem.yaml"), by_hand).unwrap();
    bench.call("workspace.reload", json!({})).await;
    for (id, name, file, text) in [
        ("hong", "dở dang", "monitors/dở dang.yaml", broken),
        ("tay", "Đơn hàng ban đêm", "monitors/dem.yaml", by_hand),
    ] {
        bench.call("monitor.remove", json!({ "id": id })).await;
        assert!(!bench.root().join(file).exists());
        assert_eq!(listed(&bench, id).await["name"], name);
        bench.call("monitor.restore", json!({ "id": id })).await;
        let back = listed(&bench, id).await;
        assert_eq!((&back["name"], &back["path"]), (&json!(name), &json!(file)));
        assert_eq!(fs::read_to_string(bench.root().join(file)).unwrap(), text);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restored_monitor_takes_another_file_when_its_own_is_taken() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Đơn hàng" }))
        .await;
    let doc = json!({ "doc": { "name": "Đêm", "targets": [shop] } });
    let first = bench.call("monitor.save", doc.clone()).await;
    bench
        .call("monitor.remove", json!({ "id": first["id"] }))
        .await;
    let second = bench.call("monitor.save", doc).await;
    assert_eq!(second["path"], first["path"]);
    bench
        .call("monitor.restore", json!({ "id": first["id"] }))
        .await;
    let back = listed(&bench, first["id"].as_str().unwrap()).await;
    assert_ne!(back["path"], second["path"]);
    assert_eq!(back["name"], "Đêm");
}

/// File hỏng thì chỉ có một chuyện để nói, không phải thêm "không còn gì để chạy".
#[tokio::test(flavor = "multi_thread")]
async fn a_broken_file_is_not_also_reported_as_having_nothing_to_run() {
    let bench = Bench::new().await;
    let dir = bench.root().join("monitors");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("hong.yaml"), "id: hong\nname: [chưa đóng\n").unwrap();
    bench.call("workspace.reload", json!({})).await;
    let problem = listed(&bench, "hong").await["problem"].clone();
    assert!(problem.is_string(), "{problem}");
    let found = bench.call("monitor.check", json!({ "id": "hong" })).await;
    assert_eq!(found, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_environment_is_not_something_a_monitor_can_run() {
    let bench = Bench::new().await;
    let real = bench
        .add(None, json!({ "kind": "environment", "name": "Thật" }))
        .await;
    let doc = json!({ "name": "Đêm", "targets": [real] });
    let refused = bench.fails("monitor.save", json!({ "doc": doc })).await;
    assert!(refused.message.contains("collection, folder hay request"));
    assert_eq!(bench.call("monitor.list", json!({})).await, json!([]));
}
