use std::fs;

use s1post_service::{AppEvent, ErrorCode};
use serde_json::json;

use crate::support::{Bench, heard, request};

#[tokio::test(flavor = "multi_thread")]
async fn a_created_workspace_is_remembered_and_can_be_opened_again() {
    let bench = Bench::new().await.restart().await;
    let info = bench.call("workspace.info", json!({})).await;
    assert_eq!(info["name"], "Kho");
    let known = bench.call("workspace.list", json!({})).await;
    assert_eq!(known.as_array().unwrap().len(), 1);
    assert_eq!(known[0]["id"], info["id"]);
    let folder = bench
        .call("workspace.inspect", json!({ "path": bench.root() }))
        .await;
    assert_eq!(
        folder,
        json!({
            "path": bench.root(), "exists": true, "isWorkspace": true, "hasFiles": true,
            "inside": null,
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plain_folder_is_not_opened_as_a_workspace() {
    let bench = Bench::new().await;
    let params = json!({ "path": bench.data_dir() });
    let error = bench.fails("workspace.open", params).await;
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn work_on_files_needs_an_open_workspace() {
    let bench = Bench::new().await;
    let result = bench.app.call(None, "workspace.tree", json!({})).await;
    assert_eq!(result.unwrap_err().code, ErrorCode::NoWorkspace);
    bench.call("workspace.close", json!({})).await;
    let error = bench.fails("workspace.tree", json!({})).await;
    assert_eq!(error.code, ErrorCode::NoWorkspace);
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_parameters_name_the_method() {
    let bench = Bench::new().await;
    let error = bench.fails("item.read", json!({ "id": 1 })).await;
    assert_eq!(error.code, ErrorCode::Invalid);
    assert!(
        error.message.starts_with("item.read: "),
        "{}",
        error.message
    );
    let error = bench.fails("khong.co", json!({})).await;
    assert_eq!(error.code, ErrorCode::Invalid);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tree_has_what_the_sidebar_shows() {
    let bench = Bench::new().await;
    let environment = json!({ "kind": "environment", "name": "Thật", "color": "red" });
    let environment = bench.add(None, environment).await;
    let child = json!({ "kind": "environment", "name": "Nháy", "extends": environment });
    let child = bench.add(None, child).await;
    let shop = json!({
        "kind": "collection", "name": "Cửa hàng", "status": "Đang làm", "environments": [child],
    });
    let shop = bench.add(None, shop).await;
    let folder = bench
        .add(Some(&shop), json!({ "kind": "folder", "name": "Đơn" }))
        .await;
    let doc = json!({
        "kind": "request", "name": "Tạo đơn", "method": "POST", "url": "{{base}}/don",
        "tags": ["gấp"],
        "examples": [{ "id": "e1", "name": "Thành công", "response": { "status": 201 } }],
    });
    let create = bench.add(Some(&folder), doc).await;

    let tree = bench.call("workspace.tree", json!({})).await;
    assert_eq!(tree["collections"], json!([shop]));
    assert_eq!(tree["environments"], json!([environment, child]));
    assert_eq!(tree["nodes"][&child]["extends"], json!(environment));
    assert_eq!(tree["nodes"][&shop]["environments"], json!([child]));
    assert_eq!(tree["nodes"][&shop]["status"], "Đang làm");
    assert_eq!(tree["nodes"][&shop]["children"], json!([folder]));
    assert_eq!(tree["nodes"][&environment]["color"], "red");
    let node = &tree["nodes"][&create];
    assert_eq!(node["parent"], json!(folder));
    assert_eq!(node["method"], "POST");
    assert_eq!(node["url"], "{{base}}/don");
    assert_eq!(node["tags"], json!(["gấp"]));
    assert_eq!(
        node["examples"],
        json!([{ "id": "e1", "name": "Thành công", "status": 201, "baseline": false }])
    );
    let nodes = bench
        .call("workspace.nodes", json!({ "ids": [create, "khong-co"] }))
        .await;
    assert_eq!(nodes, json!([node]));
}

#[tokio::test(flavor = "multi_thread")]
async fn files_changed_by_another_program_are_announced() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let view = bench.call("item.read", json!({ "id": id })).await;
    // Những lần ghi của chính app cũng làm hệ điều hành báo, nhưng không được thành sự kiện nữa.
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    let mut events = bench.app.events();
    let path = view["path"].as_str().unwrap();
    let text = fs::read_to_string(path).unwrap();
    fs::write(path, text.replace("http://a.test", "http://b.test")).unwrap();

    let event = heard(&mut events, |event| {
        matches!(event, AppEvent::ItemsChanged { .. })
    })
    .await;
    let AppEvent::ItemsChanged { changed, added, .. } = event else {
        unreachable!()
    };
    assert_eq!((changed, added), (vec![id.clone()], vec![]));
    assert_eq!(bench.node(&id).await["url"], "http://b.test");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_file_is_shown_with_its_problem() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let view = bench.call("item.read", json!({ "id": id })).await;
    fs::write(view["path"].as_str().unwrap(), "name: [Xem\n").unwrap();
    bench.call("workspace.reload", json!({})).await;
    let tree = bench.call("workspace.tree", json!({})).await;
    let broken: Vec<_> = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|node| !node["problem"].is_null())
        .collect();
    assert_eq!(broken.len(), 1);
    assert_eq!(broken[0]["problem"]["path"], view["path"]);
    let error = bench
        .fails("item.read", json!({ "id": broken[0]["id"] }))
        .await;
    assert_eq!(error.code, ErrorCode::Refused);
}
