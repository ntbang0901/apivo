//! Mục không phải HTTP trong Git và trong lịch sử thay đổi.

use std::fs;

use serde_json::{Value, json};

use crate::{
    git::{Kit, git, pair},
    item_kinds::socket,
};

fn told(change: &Value) -> Vec<(&str, &str)> {
    let parts = change["parts"].as_array().unwrap();
    parts
        .iter()
        .map(|part| {
            let name = part["name"].as_str().unwrap_or_default();
            (part["part"].as_str().unwrap(), name)
        })
        .collect()
}

#[tokio::test]
async fn a_websocket_is_told_apart_from_a_request_in_git_and_in_the_history() {
    let kit = Kit::new().await;
    let (shop, _) = kit.committed().await;
    let id = kit.bench.add(Some(&shop), socket("Giá trực tiếp")).await;
    let status = kit.status().await;
    let added = &status["changes"][0];
    assert_eq!(added["name"], "Giá trực tiếp");
    assert_eq!(
        (&added["kind"], &added["method"]),
        (&json!("websocket"), &Value::Null)
    );
    kit.commit("Thêm giá").await;

    kit.change(&id, |doc| {
        doc["message"]["text"] = "khác".into();
        doc["messages"][0]["text"] = "pong gia".into();
        doc["connection"] = json!({ "protocols": ["gia.v2"], "reconnectAttempts": 3 });
    })
    .await;
    let status = kit.status().await;
    assert_eq!(
        told(&status["changes"][0]),
        [
            ("message", "text"),
            ("messages", "Đăng ký"),
            ("connection", "protocols"),
            ("connection", "reconnectAttempts"),
        ]
    );
    kit.commit("Đổi tin").await;

    let versions = kit.bench.call("change.list", json!({ "id": id })).await;
    let versions: Vec<&Value> = versions.as_array().unwrap().iter().collect();
    assert!(versions.len() > 2, "{versions:#?}");
    for version in &versions {
        assert_eq!(version["items"][0]["kind"], "websocket", "{version}");
    }
    let mark = versions
        .iter()
        .find(|version| version["title"] == "Thêm giá")
        .map(|version| version["reference"].clone());

    kit.bench.call("item.remove", json!({ "ids": [id] })).await;
    let params = json!({ "id": shop, "reference": mark });
    let steps = kit.bench.call("change.preview", params.clone()).await;
    assert_eq!(
        (&steps[0]["step"], &steps[0]["kind"], &steps[0]["method"]),
        (&json!("bringBack"), &json!("websocket"), &Value::Null),
        "{steps}"
    );
    kit.bench.call("change.restoreTree", params).await;
    assert_eq!(kit.bench.node(&id).await["kind"], "websocket");
    assert_eq!(
        kit.doc(&id).await["message"],
        socket("Giá trực tiếp")["message"]
    );
}

#[tokio::test]
async fn a_websocket_changed_on_both_sides_waits_for_a_choice() {
    let (kit, item, other) = pair().await;
    let shop = kit.bench.node(&item).await["parent"].clone();
    let id = kit.bench.add(shop.as_str(), socket("Giá")).await;
    kit.commit("Thêm giá").await;
    kit.bench.call("git.push", json!({ "job": "j" })).await;

    git(&other, &kit.config, &["pull", "-q"]);
    let file = other.join("collections/cua-hang/gia.yaml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("wss://{{may}}/gia", "wss://cua-ho.test"),
    )
    .unwrap();
    git(&other, &kit.config, &["commit", "-qam", "Đồng nghiệp sửa"]);
    git(&other, &kit.config, &["push", "-q"]);

    kit.change(&id, |doc| doc["url"] = "wss://cua-toi.test".into())
        .await;
    kit.commit("Đổi địa chỉ").await;
    let pulled = kit.bench.call("git.pull", json!({ "job": "j" })).await;
    assert_eq!(pulled["conflicts"], 1, "{pulled}");
    assert_eq!(kit.status().await["changes"][0]["kind"], "websocket");
    let found = kit.bench.call("git.conflicts", json!({})).await;
    assert_eq!(found[0]["kind"], "websocket");
    assert_eq!(found[0]["fields"][0]["part"], "url", "{found}");
    kit.bench
        .call(
            "git.resolve",
            json!({ "key": found[0]["key"], "choices": { "url": "theirs" } }),
        )
        .await;
    kit.bench.call("git.finish", json!({})).await;
    assert_eq!(kit.doc(&id).await["url"], "wss://cua-ho.test");
}
