use std::fs;

use s1post_service::ErrorCode;
use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn shop(bench: &Bench) -> (String, String) {
    let doc = json!({
        "kind": "collection", "name": "Cửa hàng",
        "variables": [{ "name": "khoa", "secret": true }],
    });
    let shop = bench.add(None, doc).await;
    let folder = json!({ "kind": "folder", "name": "Đơn" });
    let folder = bench.add(Some(&shop), folder).await;
    bench
        .add(Some(&folder), request("Xem", "http://a.test/don"))
        .await;
    (shop, folder)
}

async fn remove(bench: &Bench, id: &str) -> Value {
    let removed = bench.call("item.remove", json!({ "ids": [id] })).await;
    removed["trash"][0].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_trash_tells_where_things_were_and_when_they_go() {
    let bench = Bench::new().await;
    let (_, folder) = shop(&bench).await;
    remove(&bench, &folder).await;
    let list = bench.call("trash.list", json!({})).await;
    let item = &list[0];
    assert_eq!(item["method"], Value::Null);
    assert_eq!(item["trail"], json!(["Cửa hàng"]));
    assert_eq!(item["inside"], 1);
    assert_eq!(item["workspaceName"], "Kho");
    assert_eq!(item["workspacePath"], json!(bench.root()));
    let kept = item["expiresAt"].as_i64().unwrap() - item["removedAt"].as_i64().unwrap();
    assert_eq!(kept, 30 * 24 * 60 * 60 * 1000);

    keep_for(&bench, 0).await;
    let list = bench.call("trash.list", json!({})).await;
    assert_eq!(list[0]["expiresAt"], Value::Null);
}

async fn keep_for(bench: &Bench, days: u32) {
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["trashDays"] = json!(days);
    let params = json!({ "settings": settings });
    bench.call("settings.set", params).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_in_the_trash_can_be_read_before_it_comes_back() {
    let bench = Bench::new().await;
    let (_, folder) = shop(&bench).await;
    let id = remove(&bench, &folder).await;
    let content = bench.call("trash.peek", json!({ "id": id })).await;
    assert_eq!(content["root"], json!(folder));
    assert_eq!(content["nodes"][0]["name"], "Đơn");
    assert_eq!(content["nodes"][1]["name"], "Xem");
    let params = json!({ "id": id, "item": content["nodes"][1]["id"] });
    let doc = bench.call("trash.read", params).await;
    assert_eq!(doc["url"], "http://a.test/don");
}

#[tokio::test(flavor = "multi_thread")]
async fn things_can_come_back_to_another_workspace() {
    let bench = Bench::new().await;
    let (shop, folder) = shop(&bench).await;
    let path = bench.root().with_file_name("kho-hai");
    let params = json!({ "path": path, "name": "Kho hai" });
    let other = bench.app.call(None, "workspace.create", params).await;
    let other = other.unwrap()["id"].clone();
    let doc = json!({ "kind": "collection", "name": "Nhận" });
    let params = json!({ "doc": doc, "place": {} });
    let made = bench.app.call(other.as_str(), "item.create", params).await;
    let target = made.unwrap()["id"].clone();

    let id = remove(&bench, &folder).await;
    // The old place does not exist in the other workspace, so one must be chosen.
    let params = json!({ "id": id, "workspace": path });
    let error = bench.fails("trash.restore", params).await;
    assert_eq!(error.code, ErrorCode::Refused);
    let params = json!({ "id": id, "workspace": path, "place": { "parent": target } });
    let back = bench.call("trash.restore", params).await;
    assert_eq!(back["workspace"], other);
    assert_eq!(bench.node(&shop).await["children"], json!([]));
    let tree = bench.app.call(other.as_str(), "workspace.tree", json!({}));
    let tree = tree.await.unwrap();
    assert_eq!(tree["nodes"][&folder]["parent"], target);
    // Nothing left in the trash directory.
    let left = bench.data_dir().join("trash").join(&bench.workspace);
    assert_eq!(fs::read_dir(left).unwrap().count(), 0);

    // From another workspace's window it can still be restored to the right one.
    let id = remove(&bench, &shop).await;
    let params = json!({ "id": id });
    let back = bench.app.call(other.as_str(), "trash.restore", params);
    assert_eq!(back.await.unwrap()["workspace"], json!(bench.workspace));
    assert!(!bench.node(&shop).await.is_null());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_restored_elsewhere_brings_its_values_but_not_its_secrets() {
    let bench = Bench::new().await;
    let (shop, folder) = shop(&bench).await;
    for (name, value, secret) in [("khoa", "rat-kin", true), ("host", "http://may-toi", false)] {
        let params = json!({ "scope": shop, "name": name, "value": value, "secret": secret });
        bench.call("variables.set", params).await;
    }
    let path = bench.root().with_file_name("kho-hai");
    let params = json!({ "path": path, "name": "Kho hai" });
    let other = bench.app.call(None, "workspace.create", params).await;
    let other = other.unwrap()["id"].clone();

    let id = remove(&bench, &folder).await;
    let params = json!({ "id": id, "workspace": path, "newCollection": "Lấy lại" });
    let back = bench.call("trash.restore", params).await;
    let tree = bench.app.call(other.as_str(), "workspace.tree", json!({}));
    let nodes = tree.await.unwrap()["nodes"].clone();
    let parent = back["parent"].clone();
    assert_eq!(nodes[back["id"].as_str().unwrap()]["parent"], parent);
    assert_eq!(nodes[parent.as_str().unwrap()]["name"], "Lấy lại");

    let id = remove(&bench, &shop).await;
    let params = json!({ "id": id, "workspace": path });
    let back = bench.call("trash.restore", params).await;
    assert_eq!(back["left"], json!(["khoa"]));
    let params = json!({ "scope": back["id"] });
    let there = bench
        .app
        .call(other.as_str(), "variables.local", params)
        .await
        .unwrap();
    assert_eq!(there[0]["name"], "host");
    assert_eq!(there.as_array().unwrap().len(), 1);
    let left = bench
        .call("variables.local", json!({ "scope": shop }))
        .await;
    assert!(
        left.as_array()
            .unwrap()
            .iter()
            .all(|one| one["name"] != "khoa")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn purging_forgets_the_secrets_too() {
    let bench = Bench::new().await;
    let (shop, _) = shop(&bench).await;
    let set = json!({ "scope": shop, "name": "khoa", "value": "rat-kin", "secret": true });
    bench.call("variables.set", set).await;
    let local = json!({ "scope": shop });

    let id = remove(&bench, &shop).await;
    bench.call("trash.restore", json!({ "id": id })).await;
    let kept = bench.call("variables.local", local.clone()).await;
    assert_eq!(kept.as_array().unwrap().len(), 1);

    let id = remove(&bench, &shop).await;
    bench.call("trash.purge", json!({ "ids": [id] })).await;
    assert_eq!(bench.call("variables.local", local).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn old_things_leave_the_trash_when_a_workspace_opens() {
    let bench = Bench::new().await;
    let (_, folder) = shop(&bench).await;
    remove(&bench, &folder).await;
    let bench = bench.restart().await;
    assert_eq!(count(&bench).await, 1);

    // As if deleted 31 days ago.
    let db = s1post_local::Db::open(&bench.data_dir().join("s1post.db")).unwrap();
    let mut entry = db.trash().unwrap().remove(0);
    entry.removed_at -= 31 * 24 * 60 * 60 * 1000;
    db.add_trash(&entry).unwrap();
    drop(db);
    let bench = bench.restart().await;
    for _ in 0..100 {
        if count(&bench).await == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(count(&bench).await, 0);
    let left = bench.data_dir().join("trash").join(&bench.workspace);
    assert_eq!(fs::read_dir(left).unwrap().count(), 0);
}

async fn count(bench: &Bench) -> usize {
    let list = bench.call("trash.list", json!({})).await;
    list.as_array().unwrap().len()
}
