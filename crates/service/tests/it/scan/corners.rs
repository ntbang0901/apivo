//! Những ca lạ: file hỏng, tên biến bị che, giá trị chỉ còn trong lịch sử.

use serde_json::{Value, json};

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_name_hidden_by_an_environment_is_never_reused() {
    let bench = Bench::new().await;
    let group = json!({
        "kind": "collection",
        "name": "Kho sách",
        "variables": [{ "name": "token", "value": key(), "enabled": true }],
    });
    let group = bench.add(None, group).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let env = json!({
        "kind": "environment",
        "name": "Thật",
        "variables": [{ "name": "token", "value": "của máy khác", "enabled": true }],
    });
    bench.add(None, env).await;

    let places = json!([at(&id, "/headers/0/value", 6)]);
    keep_in_variable(&bench, json!([]), places).await;
    // `{{token}}` sẽ lấy giá trị của môi trường.
    let doc = read(&bench, &id).await;
    assert_eq!(doc["headers"][0]["value"], "token {{github_pat}}");
    assert_eq!(reveal(&bench, &group, "github_pat").await, key());

    // Cất lần nữa, lúc hai biến của collection đã cùng giữ khóa này.
    let next = bench.add(Some(&group), with_key("Phim")).await;
    let places = json!([at(&next, "/headers/0/value", 6)]);
    keep_in_variable(&bench, json!([]), places).await;
    let doc = read(&bench, &next).await;
    assert_eq!(doc["headers"][0]["value"], "token {{github_pat}}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_placeholder_does_not_stop_the_export_of_a_blocked_workspace() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let mut doc = request("Sách", "https://a.vn");
    doc["headers"] = json!([{ "name": "X-Api-Key", "value": "changeme" }]);
    bench.add(Some(&group), doc).await;
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let plan = bench
        .call("export.plan", json!({ "format": "postman" }))
        .await;
    assert_eq!(plan["blocked"], false, "{plan}");
    let path = bench.dir().join("ra.json");
    bench
        .call("export.write", json!({ "format": "postman", "path": path }))
        .await;
    assert!(path.exists());
}
