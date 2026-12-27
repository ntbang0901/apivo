//! Request gRPC đi qua mọi việc của cây, xuất, nhập và chạy cả bộ.

use serde_json::{Value, json};

use crate::support::{Bench, heard, request};
use s1post_service::AppEvent;

fn grpc(name: &str) -> Value {
    json!({
        "kind": "grpc",
        "name": name,
        "url": "grpcs://{{may}}",
        "method": "shop.v1.Orders/Create",
        "metadata": [{ "name": "x-nguon", "value": "{{may}}" }],
        "auth": { "type": "bearer", "token": "{{may}}" },
        "messages": [{ "name": "Đơn gia", "text": "{ \"may\": \"{{may}}\", \"ghi_chu\": \"gia\" }" }],
        "tags": ["gia"],
    })
}

async fn shop(bench: &Bench) -> (String, String) {
    let shop = json!({
        "kind": "collection",
        "name": "Cửa hàng",
        "variables": [{ "name": "may", "value": "a.test" }],
    });
    let shop = bench.add(None, shop).await;
    let id = bench.add(Some(&shop), grpc("Tạo đơn")).await;
    (shop, id)
}

async fn doc_of(bench: &Bench, id: &Value) -> Value {
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grpc_item_is_copied_trashed_and_restored() {
    let bench = Bench::new().await;
    let (shop, id) = shop(&bench).await;
    let node = bench.node(&id).await;
    assert_eq!(node["kind"], "grpc");

    let copy = bench.call("item.duplicate", json!({ "id": id })).await["id"].clone();
    assert_eq!(
        doc_of(&bench, &copy).await["messages"][0]["name"],
        "Đơn gia"
    );

    let removed = bench.call("item.remove", json!({ "ids": [id] })).await;
    let trash = bench.call("trash.list", json!({})).await;
    assert_eq!(trash[0]["kind"], "grpc");
    bench
        .call("trash.restore", json!({ "id": removed["trash"][0] }))
        .await;
    assert_eq!(bench.node(&shop).await["children"], json!([id, copy]));
}

#[tokio::test(flavor = "multi_thread")]
async fn search_replace_and_variable_rename_reach_every_part_of_a_grpc_item() {
    let bench = Bench::new().await;
    let (shop, id) = shop(&bench).await;
    let scope = json!({
        "query": { "text": "gia", "case": false, "marks": false, "word": false, "regex": false },
        "filter": { "tags": ["gia"] },
        "drafts": [],
    });
    let found = bench
        .call("search.find", json!({ "search": "tim", "scope": scope }))
        .await;
    let pointers: Vec<&str> = found["items"][0]["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["pointer"].as_str().unwrap())
        .collect();
    assert_eq!(
        pointers,
        ["/tags/0", "/messages/0/name", "/messages/0/text"],
        "{found}"
    );
    let params = json!({ "scope": scope, "with": "phi", "stamp": found["stamp"], "skip": [] });
    bench.call("search.replace", params).await;
    let doc = doc_of(&bench, &json!(id)).await;
    assert_eq!(doc["messages"][0]["name"], "Đơn phi");

    let params =
        json!({ "scope": shop, "name": "may", "to": "server", "others": [], "drafts": [] });
    bench.call("variables.rename", params).await;
    let doc = doc_of(&bench, &json!(id)).await;
    assert_eq!(doc["url"], "grpcs://{{server}}");
    assert_eq!(doc["metadata"][0]["value"], "{{server}}");
    assert_eq!(doc["auth"]["token"], "{{server}}");
    assert!(
        doc["messages"][0]["text"]
            .as_str()
            .unwrap()
            .contains("{{server}}"),
        "{doc}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grpc_file_comes_back_through_import() {
    let bench = Bench::new().await;
    shop(&bench).await;
    let source = bench.root().join("collections/cua-hang");
    let params = json!({ "id": "lại", "sources": [{ "type": "path", "path": source }] });
    let plan = bench.call("import.read", params).await;
    let file = &plan["files"][0];
    assert_eq!(file["error"], Value::Null, "{plan}");
    assert_eq!(file["counts"]["requests"], 1, "{plan}");
    assert_eq!(
        file["collections"][0]["outline"][0]["kind"], "grpc",
        "{plan}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_export_says_what_it_leaves_out_and_points_at_passwords() {
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Kho" });
    let shop = bench.add(None, shop).await;
    let mut doc = grpc("Giá");
    doc["metadata"] = json!([{ "name": "x-api-key", "value": "viet-thang-5555" }]);
    doc["messages"][0]["text"] = json!(r#"{"password":"viet-thang-7777"}"#);
    let id = bench.add(Some(&shop), doc).await;

    let selection = |format: &str| json!({ "items": [shop], "format": format });
    let plan = bench.call("export.plan", selection("s1post")).await;
    let plain = plan["plain"].as_array().unwrap().iter();
    let found: Vec<&str> = plain.map(|one| one["pointer"].as_str().unwrap()).collect();
    assert_eq!(found, ["/metadata/0/value", "/messages/0/text"], "{plan}");
    assert!(!plan.to_string().contains("viet-thang"), "{plan}");

    for format in ["postman", "http"] {
        let plan = bench.call("export.plan", selection(format)).await;
        let omissions = plan["omissions"].as_array().unwrap();
        let note = omissions
            .iter()
            .find(|one| one["item"] == id)
            .unwrap_or_else(|| panic!("{format}: {plan}"));
        assert_eq!(
            note["note"],
            json!({ "code": "itemNotWritten", "kind": "gRPC" }),
            "{format}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn running_a_collection_leaves_grpc_out() {
    let server = s1post_testkit::Server::start();
    let bench = Bench::new().await;
    let (shop, _) = shop(&bench).await;
    bench
        .add(Some(&shop), request("Sách", server.url("/sach")))
        .await;
    let mut events = bench.app.events();
    let entry = bench
        .call("run.start", json!({ "targets": [shop], "config": {} }))
        .await;
    let ended = |event: &AppEvent| matches!(event, AppEvent::RunEnded { entry: done } if json!(done.id) == entry["id"]);
    heard(&mut events, ended).await;
    let opened = bench.call("run.open", json!({ "run": entry["id"] })).await;
    assert_eq!(opened["entry"]["counts"]["done"], 1, "{opened}");
    assert_eq!(opened["entry"]["counts"]["failed"], 0, "{opened}");
}
