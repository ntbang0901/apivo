//! Mục không phải HTTP trong Git và trong lịch sử thay đổi.

use std::fs;

use serde_json::{Value, json};

use crate::{
    git::{Kit, git, pair},
    grpc_items::grpc,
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

#[tokio::test]
async fn a_grpc_item_goes_through_git_with_its_proto_files_and_waits_for_a_choice() {
    let (kit, item, other) = pair().await;
    let shop = kit.bench.node(&item).await["parent"].clone();
    let mut doc = grpc("Tạo đơn");
    doc["definition"] = json!({ "files": ["proto/shop.proto"] });
    let root = kit.bench.root();
    fs::create_dir_all(root.join("proto")).unwrap();
    fs::write(root.join("proto/shop.proto"), "syntax = \"proto3\";\n").unwrap();
    let id = kit.bench.add(shop.as_str(), doc).await;
    let status = kit.status().await;
    let changes = status["changes"].as_array().unwrap();
    let mut told_of: Vec<_> = changes
        .iter()
        .map(|change| (change["name"].as_str().unwrap(), change["own"] == true))
        .collect();
    told_of.sort_unstable();
    assert_eq!(
        told_of,
        [("Tạo đơn", true), ("proto/shop.proto", true)],
        "{status}"
    );
    kit.commit("Thêm lời gọi").await;
    kit.bench.call("git.push", json!({ "job": "j" })).await;
    git(&other, &kit.config, &["pull", "-q"]);
    assert!(other.join("proto/shop.proto").is_file());

    kit.change(&id, |doc| {
        doc["messages"][0]["text"] = "{}".into();
        doc["metadata"][0]["value"] = "khác".into();
        doc["definition"]["importPaths"] = json!(["proto"]);
        doc["options"] = json!({ "deadlineMs": 500 });
    })
    .await;
    let status = kit.status().await;
    let mut parts = told(&status["changes"][0]);
    parts.sort_unstable();
    assert_eq!(
        parts,
        [
            ("definition", "importPaths"),
            ("messages", "Đơn gia"),
            ("metadata", "x-nguon"),
            ("options", "deadlineMs"),
        ]
    );
    let versions = kit.bench.call("change.list", json!({ "id": id })).await;
    for version in versions.as_array().unwrap() {
        assert_eq!(version["items"][0]["kind"], "grpc", "{version}");
    }

    let path = kit.bench.node(&id).await;
    let path = kit
        .bench
        .call("item.read", json!({ "id": path["id"] }))
        .await["path"]
        .clone();
    let path = std::path::Path::new(path.as_str().unwrap());
    let theirs = other.join(path.strip_prefix(&root).unwrap());
    let text = fs::read_to_string(&theirs).unwrap();
    fs::write(&theirs, text.replace("grpcs://{{may}}", "cua-ho.test")).unwrap();
    git(&other, &kit.config, &["commit", "-qam", "Đổi"]);
    git(&other, &kit.config, &["push", "-q"]);
    kit.change(&id, |doc| doc["url"] = "cua-toi.test".into())
        .await;
    kit.commit("Đổi địa chỉ").await;
    let pulled = kit.bench.call("git.pull", json!({ "job": "j" })).await;
    assert_eq!(pulled["conflicts"], 1, "{pulled}");
    let found = kit.bench.call("git.conflicts", json!({})).await;
    assert_eq!(found[0]["kind"], "grpc");
    assert_eq!(found[0]["fields"][0]["part"], "url", "{found}");
    let choice = json!({ "key": found[0]["key"], "choices": { "url": "theirs" } });
    kit.bench.call("git.resolve", choice).await;
    kit.bench.call("git.finish", json!({})).await;
    let doc = kit.doc(&id).await;
    assert_eq!(doc["url"], "cua-ho.test");
    assert_eq!(doc["messages"][0]["text"], "{}");
}

const CUSTOMERS: &str = "# của nhóm bán hàng
kind: dataset
id: d1
name: Khách
sources:
- id: s1
  name: khach
  path: datasets/files/khach.csv
views:
- id: v1
  name: giỏi
  # chỉ người trên 5 điểm
  query: SELECT * FROM khach WHERE diem > 5
";

/// Workspace có một dataset đã commit và đẩy lên, kèm bản sao của đồng nghiệp.
async fn dataset_pair() -> (Kit, std::path::PathBuf) {
    let (kit, _, other) = pair().await;
    let root = kit.bench.root();
    fs::create_dir_all(root.join("datasets/files")).unwrap();
    fs::write(root.join("datasets/khach.yaml"), CUSTOMERS).unwrap();
    fs::write(
        root.join("datasets/files/khach.csv"),
        "ten,diem\nAn,10\nBình,3\n",
    )
    .unwrap();
    kit.bench.call("workspace.reload", json!({})).await;
    let status = kit.status().await;
    let changes = status["changes"].as_array().unwrap();
    // Thiếu file dữ liệu thì dataset về tới máy đồng nghiệp là hỏng.
    let own: Vec<_> = changes
        .iter()
        .map(|change| (change["name"].as_str().unwrap(), &change["own"]))
        .collect();
    assert_eq!(
        own,
        [
            ("Khách", &json!(true)),
            ("datasets/files/khach.csv", &json!(true))
        ]
    );
    kit.commit("Thêm dataset").await;
    kit.bench.call("git.push", json!({ "job": "j" })).await;
    git(&other, &kit.config, &["pull", "-q"]);
    assert!(other.join("datasets/files/khach.csv").is_file());
    (kit, other)
}

fn colleague(kit: &Kit, other: &std::path::Path, from: &str, to: &str) {
    let file = other.join("datasets/khach.yaml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(from), "{text}");
    fs::write(&file, text.replace(from, to)).unwrap();
    git(other, &kit.config, &["commit", "-qam", "Đồng nghiệp sửa"]);
    git(other, &kit.config, &["push", "-q"]);
}

#[tokio::test]
async fn a_dataset_merged_by_field_keeps_the_comments_of_both_sides() {
    let (kit, other) = dataset_pair().await;
    colleague(
        &kit,
        &other,
        "name: Khách\n",
        "name: Khách\n# đọc kỹ\ndescription: của họ\n",
    );
    kit.change("d1", |doc| {
        doc["sources"][0]["path"] = "datasets/files/khac.csv".into();
        doc["views"][0]["query"] = "SELECT ten FROM khach WHERE diem > 5".into();
        let old = doc["name"].take();
        assert_eq!(old, "Khách");
        doc["name"] = "Khách quen".into();
    })
    .await;
    kit.commit("Đổi tên").await;
    let pulled = kit.bench.call("git.pull", json!({ "job": "j" })).await;
    assert_eq!(pulled["conflicts"], 0, "{pulled}");
    let doc = kit.doc("d1").await;
    assert_eq!(
        (&doc["name"], &doc["description"]),
        (&json!("Khách quen"), &json!("của họ"))
    );
    let text = fs::read_to_string(kit.bench.root().join("datasets/khach-quen.yaml")).unwrap();
    for note in ["# của nhóm bán hàng", "# chỉ người trên 5 điểm", "# đọc kỹ"] {
        assert_eq!(text.matches(note).count(), 1, "{note}: {text}");
    }
}

#[tokio::test]
async fn views_of_the_same_name_added_on_both_sides_wait_for_a_choice() {
    let (kit, other) = dataset_pair().await;
    let theirs = "views:\n- id: v3\n  name: mới\n  query: SELECT 3\n";
    colleague(&kit, &other, "views:\n", theirs);
    kit.change("d1", |doc| {
        let views = doc["views"].as_array_mut().unwrap();
        views.insert(0, json!({ "id": "v2", "name": "mới", "query": "SELECT 2" }));
    })
    .await;
    kit.commit("Thêm view").await;
    let pulled = kit.bench.call("git.pull", json!({ "job": "j" })).await;
    assert_eq!(pulled["conflicts"], 1, "{pulled}");
    let found = kit.bench.call("git.conflicts", json!({})).await;
    let fields = found[0]["fields"].as_array().unwrap();
    let parts: Vec<_> = fields.iter().map(|field| &field["part"]).collect();
    assert_eq!(parts, ["views"], "{found}");
    kit.bench
        .call(
            "git.resolve",
            json!({ "key": "d1", "choices": { "views": "theirs" } }),
        )
        .await;
    kit.bench.call("git.finish", json!({})).await;
    let doc = kit.doc("d1").await;
    let ids: Vec<_> = doc["views"].as_array().unwrap().iter().collect();
    assert_eq!(ids[0]["id"], "v3", "{doc}");
    assert_eq!(ids.len(), 2);
}

#[tokio::test]
async fn a_dataset_brought_back_from_the_history_keeps_its_comments() {
    let (kit, _) = dataset_pair().await;
    kit.change("d1", |doc| doc["description"] = "mới".into())
        .await;
    let versions = kit.bench.call("change.list", json!({ "id": "d1" })).await;
    let first = versions
        .as_array()
        .unwrap()
        .iter()
        .find(|version| version["title"] == "Thêm dataset")
        .unwrap();
    let back = json!({ "item": "d1", "reference": first["reference"] });
    kit.bench.call("change.restore", back).await;
    assert_eq!(kit.doc("d1").await["description"], "");
    let text = fs::read_to_string(kit.bench.root().join("datasets/khach.yaml")).unwrap();
    assert!(text.contains("# chỉ người trên 5 điểm"), "{text}");
    assert!(text.starts_with("# của nhóm bán hàng"), "{text}");
}
