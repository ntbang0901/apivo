use std::fs;

use s1post_local::{DATABASE, Db};
use serde_json::{Value, json};

use crate::{
    git::Kit,
    support::{Bench, request},
};

async fn list(bench: &Bench, id: &str) -> Vec<Value> {
    let found = bench.call("change.list", json!({ "id": id })).await;
    found.as_array().unwrap().clone()
}

fn told(versions: &[Value]) -> Vec<String> {
    versions
        .iter()
        .map(|version| {
            let items = version["items"].as_array().unwrap();
            let items: Vec<String> = items
                .iter()
                .map(|item| {
                    format!(
                        "{} {}",
                        item["action"].as_str().unwrap(),
                        item["name"].as_str().unwrap()
                    )
                })
                .collect();
            items.join(", ")
        })
        .collect()
}

async fn body(bench: &Bench, id: &str) -> String {
    let read = bench.call("item.read", json!({ "id": id })).await;
    read["doc"]["body"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

async fn set_body(bench: &Bench, id: &str, text: &str) {
    let mut doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    doc["body"] = json!({ "type": "text", "text": text });
    bench
        .call("item.save", json!({ "id": id, "doc": doc }))
        .await;
}

async fn shop(bench: &Bench) -> (String, String) {
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let mut doc = request("Tạo đơn", "https://a.test");
    doc["body"] = json!({ "type": "text", "text": "một" });
    let item = bench.add(Some(&collection), doc).await;
    (collection, item)
}

#[tokio::test]
async fn saves_are_kept_without_git_and_an_old_one_can_be_brought_back() {
    let bench = Bench::new().await;
    let (_, item) = shop(&bench).await;
    for text in ["hai", "ba", "bốn"] {
        set_body(&bench, &item, text).await;
    }
    let versions = list(&bench, &item).await;
    // Ba lần lưu liền nhau gộp làm một.
    assert_eq!(told(&versions), ["edited Tạo đơn", "created Tạo đơn"]);
    assert_eq!(versions[0]["items"][0]["parts"][0]["part"], "body");

    let first = &versions[1]["reference"];
    let shown = bench
        .call(
            "change.show",
            json!({ "item": item, "reference": first, "reveal": false }),
        )
        .await;
    assert!(shown["after"].as_str().unwrap().contains("một"));
    assert_eq!(shown["since"][0]["part"], "body");
    bench
        .call(
            "change.restore",
            json!({ "item": item, "reference": first }),
        )
        .await;
    assert_eq!(body(&bench, &item).await, "một");

    // Đưa về cũng là một lần lưu, nên quay lại được.
    let versions = list(&bench, &item).await;
    assert_eq!(told(&versions)[0], "restored Tạo đơn");
    bench
        .call(
            "change.restore",
            json!({ "item": item, "reference": versions[1]["reference"] }),
        )
        .await;
    assert_eq!(body(&bench, &item).await, "bốn");
}

#[tokio::test]
async fn one_field_or_a_deleted_request_can_be_brought_back() {
    let bench = Bench::new().await;
    let (_, item) = shop(&bench).await;
    let first = list(&bench, &item).await[0]["reference"].clone();
    let mut doc = bench.call("item.read", json!({ "id": item })).await["doc"].clone();
    doc["url"] = "https://moi.test".into();
    doc["body"] = json!({ "type": "text", "text": "hai" });
    bench
        .call("item.save", json!({ "id": item, "doc": doc }))
        .await;

    let params = json!({ "item": item, "reference": first, "parts": ["body"] });
    bench.call("change.restore", params).await;
    let read = bench.call("item.read", json!({ "id": item })).await;
    assert_eq!(read["doc"]["url"], "https://moi.test");
    assert_eq!(body(&bench, &item).await, "một");

    bench.call("item.remove", json!({ "ids": [item] })).await;
    let activity = bench.call("change.activity", json!({})).await;
    let activity = activity.as_array().unwrap();
    assert_eq!(activity[0]["items"][0]["action"], "removed");
    bench
        .call(
            "change.restore",
            json!({ "item": item, "reference": activity[0]["reference"] }),
        )
        .await;
    assert_eq!(body(&bench, &item).await, "một");
}

#[tokio::test]
async fn a_file_changed_while_the_app_was_closed_keeps_its_old_version() {
    let bench = Bench::new().await;
    let (_, item) = shop(&bench).await;
    let path = bench.root().join("collections/cua-hang/tao-don.yaml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("một", "sửa ngoài app")).unwrap();
    let bench = bench.restart().await;
    set_body(&bench, &item, "sau đó").await;
    let versions = list(&bench, &item).await;
    let shown = bench
        .call(
            "change.show",
            json!({ "item": item, "reference": versions[1]["reference"], "reveal": false }),
        )
        .await;
    assert!(
        shown["after"].as_str().unwrap().contains("sửa ngoài app"),
        "{shown}"
    );
}

#[tokio::test]
async fn history_never_holds_the_value_of_a_secret_variable() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "environment", "name": "Thử", "variables": [{ "name": "token", "secret": true }] });
    let id = bench.add(None, doc).await;
    let path = bench.root().join("environments/thu.yaml");
    let text = fs::read_to_string(&path).unwrap();
    let line = text
        .lines()
        .find(|line| line.ends_with("secret: true"))
        .unwrap();
    let indent = " ".repeat(line.len() - line.trim_start().len());
    let with_value = format!("secret: true\n{indent}value: khong-duoc-luu");
    fs::write(&path, text.replace("secret: true", &with_value)).unwrap();
    let bench = bench.restart().await;
    bench
        .call("item.rename", json!({ "id": id, "name": "Thử 2" }))
        .await;

    let db = Db::open_beside(
        &bench.data_dir().join(DATABASE),
        std::sync::Arc::new(s1post_local::FileKey(bench.data_dir().join("key"))),
    )
    .unwrap();
    let rows = db.changes(&bench.workspace).unwrap();
    assert!(rows.len() >= 2);
    for row in rows {
        let text = db.change_text(&bench.workspace, row.id).unwrap().unwrap();
        assert!(!text.contains("khong-duoc-luu"), "{text}");
    }
}

#[tokio::test]
async fn a_collection_goes_back_to_how_it_was_after_a_change() {
    let bench = Bench::new().await;
    let (collection, item) = shop(&bench).await;
    let folder = bench
        .add(
            Some(&collection),
            json!({ "kind": "folder", "name": "Kho" }),
        )
        .await;
    let inside = bench
        .add(Some(&folder), request("Tồn kho", "https://b.test"))
        .await;
    let mark = list(&bench, &collection).await[0]["reference"].clone();

    set_body(&bench, &item, "hỏng").await;
    bench.call("item.remove", json!({ "ids": [folder] })).await;
    let extra = bench
        .add(Some(&collection), request("Mới thêm", "https://c.test"))
        .await;

    let params = json!({ "id": collection, "reference": mark });
    let preview = bench.call("change.preview", params.clone()).await;
    let steps: Vec<(&str, &str)> = preview
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["step"].as_str().unwrap(), one["name"].as_str().unwrap()))
        .collect();
    assert_eq!(
        steps,
        [
            ("bringBack", "Kho"),
            ("remove", "Mới thêm"),
            ("revert", "Tạo đơn"),
            ("bringBack", "Tồn kho")
        ]
    );
    assert_eq!(body(&bench, &item).await, "hỏng");
    let methods: Vec<_> = preview
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["method"].as_str())
        .collect();
    assert_eq!(methods, [None, Some("GET"), Some("GET"), Some("GET")]);

    bench.call("change.restoreTree", params).await;
    assert_eq!(body(&bench, &item).await, "một");
    assert_eq!(bench.node(&inside).await["parent"], folder.as_str());
    assert_eq!(bench.node(&extra).await, Value::Null);
    let trash = bench.call("trash.list", json!({})).await;
    assert!(
        trash
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["name"] == "Mới thêm")
    );
}

#[tokio::test]
async fn the_history_of_a_folder_follows_it_through_a_rename() {
    let kit = Kit::new().await;
    let (collection, _) = kit.committed().await;
    let folder = kit
        .bench
        .add(
            Some(&collection),
            json!({ "kind": "folder", "name": "Kho" }),
        )
        .await;
    kit.bench
        .add(Some(&folder), request("Tồn kho", "https://b.test"))
        .await;
    kit.commit("Thêm kho").await;
    kit.bench
        .call("item.rename", json!({ "id": folder, "name": "Nhà kho" }))
        .await;
    kit.commit("Đổi tên folder").await;

    let commits: Vec<Value> = list(&kit.bench, &folder)
        .await
        .into_iter()
        .filter(|version| !version["title"].is_null())
        .collect();
    let titles: Vec<&Value> = commits.iter().map(|version| &version["title"]).collect();
    assert_eq!(titles, ["Đổi tên folder", "Thêm kho"]);
    // Request bên trong chỉ đổi chỗ theo folder, không phải mới tạo.
    let renamed = told(&commits[..1]).remove(0);
    assert!(renamed.contains("moved Tồn kho"), "{renamed}");
}

#[tokio::test]
async fn git_commits_are_part_of_the_history_and_follow_a_rename() {
    let kit = Kit::new().await;
    let (collection, item) = kit.committed().await;
    kit.bench
        .call("item.rename", json!({ "id": item, "name": "Đặt hàng" }))
        .await;
    kit.change(&item, |doc| doc["url"] = "https://moi.test".into())
        .await;
    kit.commit("Đổi tên và địa chỉ").await;

    let versions = list(&kit.bench, &item).await;
    let commits: Vec<&Value> = versions
        .iter()
        .filter(|version| !version["title"].is_null())
        .collect();
    assert_eq!(commits.len(), 2, "{versions:#?}");
    assert_eq!(commits[0]["title"], "Đổi tên và địa chỉ");
    assert_eq!(commits[0]["author"], "Người Thử");
    let parts: Vec<&str> = commits[0]["items"][0]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["part"].as_str().unwrap())
        .collect();
    assert_eq!(parts, ["name", "url"]);

    let first = &commits[1]["reference"];
    kit.bench
        .call(
            "change.restore",
            json!({ "item": item, "reference": first }),
        )
        .await;
    assert_eq!(kit.doc(&item).await["name"], "Tạo đơn 🛒");

    let of_collection = list(&kit.bench, &collection).await;
    let start = of_collection
        .iter()
        .rfind(|version| version["title"] == "Bắt đầu")
        .unwrap();
    let params = json!({ "id": collection, "reference": start["reference"] });
    kit.change(&item, |doc| doc["url"] = "https://khac.test".into())
        .await;
    kit.bench.call("change.restoreTree", params).await;
    assert_eq!(kit.doc(&item).await["url"], "https://api.example.test/don");
}

#[tokio::test]
async fn a_request_deleted_in_a_commit_comes_back_to_where_it_was() {
    let kit = Kit::new().await;
    let (collection, item) = kit.committed().await;
    kit.bench
        .call("item.remove", json!({ "ids": [item] }))
        .await;
    kit.commit("Xóa đơn").await;
    let activity = kit.bench.call("change.activity", json!({})).await;
    let deleted = activity
        .as_array()
        .unwrap()
        .iter()
        .find(|version| version["title"] == "Xóa đơn")
        .unwrap();
    kit.bench
        .call(
            "change.restore",
            json!({ "item": item, "reference": deleted["reference"] }),
        )
        .await;
    assert_eq!(kit.bench.node(&item).await["parent"], collection.as_str());
}

#[tokio::test]
async fn reordering_between_two_edits_does_not_add_a_version() {
    let bench = Bench::new().await;
    let (collection, item) = shop(&bench).await;
    bench
        .add(Some(&collection), request("Thứ hai", "https://b.test"))
        .await;
    set_body(&bench, &item, "hai").await;
    bench
        .call(
            "item.move",
            json!({ "ids": [item], "place": { "parent": collection, "index": 2 } }),
        )
        .await;
    set_body(&bench, &item, "ba").await;
    assert_eq!(
        told(&list(&bench, &item).await),
        ["edited Tạo đơn", "created Tạo đơn"]
    );
}

#[tokio::test]
async fn going_back_past_the_kept_versions_does_not_throw_things_away() {
    let bench = Bench::new().await;
    let (collection, item) = shop(&bench).await;
    let other = bench
        .add(Some(&collection), request("Sửa nhiều", "https://b.test"))
        .await;
    let mark = list(&bench, &collection).await[0]["reference"].clone();
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["changes"]["keep"] = 1.into();
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    set_body(&bench, &item, "đã đổi").await;
    let params = json!({ "id": collection, "reference": mark });
    let steps = bench.call("change.preview", params).await;
    assert!(!steps.to_string().contains("remove"), "{steps:#}");
    assert_ne!(bench.node(&other).await, Value::Null);
}
