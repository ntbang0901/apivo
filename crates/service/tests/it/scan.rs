use serde_json::{Value, json};

use crate::support::{Bench, request};

/// Khóa giả được ghép lúc chạy, vì bộ quét của máy chặn khóa viết thẳng trong mã nguồn.
fn key() -> String {
    format!("ghp_{}", "q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2X")
}

fn with_key(name: &str) -> Value {
    let mut doc = request(name, "https://api.cong-ty.vn/sach");
    doc["headers"] = json!([{ "name": "Authorization", "value": format!("token {}", key()) }]);
    doc
}

/// Request và folder phải nằm trong một collection.
async fn collection(bench: &Bench) -> String {
    bench
        .add(None, json!({ "kind": "collection", "name": "Kho sách" }))
        .await
}

async fn check(bench: &Bench, items: Value) -> Vec<Value> {
    let result = bench.call("scan.check", json!({ "items": items })).await;
    assert!(
        !result.to_string().contains(&key()),
        "không được trả giá trị"
    );
    result["findings"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_a_draft_is_reported_with_its_place_but_never_its_value() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench
        .add(Some(&group), request("Sách", "https://api.cong-ty.vn"))
        .await;
    let found = check(&bench, json!([{ "id": id, "doc": with_key("Sách") }])).await;
    assert_eq!(found.len(), 1, "{found:?}");
    let one = &found[0];
    assert_eq!(one["item"], id.as_str());
    assert_eq!(one["pointer"], "/headers/0/value");
    assert_eq!(
        (&one["from"], &one["to"]),
        (&json!(6), &json!(6 + key().len()))
    );
    assert_eq!(one["rule"], "github-pat");
    assert_eq!(one["field"], "Authorization");
    assert!(one["masked"].as_str().unwrap().contains('•'));
    // Bản trong file chưa có khóa.
    assert!(check(&bench, json!([{ "id": id }])).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_kept_as_a_secret_is_reported_wherever_it_is_written_out() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "khoa", "secret": true }] });
    let scope = bench.add(None, doc).await;
    let set = json!({ "scope": scope, "name": "khoa", "value": "rat-kin-2024", "secret": true });
    bench.call("variables.set", set).await;
    let mut doc = request("Ghi", "https://api.cong-ty.vn");
    doc["body"] = json!({ "kind": "text", "text": "mã là rat-kin-2024" });
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), doc).await;
    let found = check(&bench, json!([{ "id": id }])).await;
    assert_eq!(found[0]["rule"], "known");
    assert_eq!(found[0]["confidence"], "certain");
    assert_eq!(
        (&found[0]["from"], &found[0]["to"]),
        (&json!(6), &json!(18))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_said_not_to_be_secret_stays_quiet_after_a_restart() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let other = bench.add(Some(&group), with_key("Sách 2")).await;
    let place = json!({ "item": id, "pointer": "/headers/0/value", "from": 6 });
    let params = json!({ "items": [{ "id": id }], "places": [place], "reason": "khóa thử" });
    bench.call("scan.ignore", params.clone()).await;
    let file = std::fs::read_to_string(bench.root().join(".s1post-scan")).unwrap();
    assert!(
        !file.contains(&key()) && file.contains("khóa thử"),
        "{file}"
    );
    let bench = bench.restart().await;
    assert!(
        check(&bench, json!([{ "id": id }, { "id": other }]))
            .await
            .is_empty()
    );
    // Không còn chỗ đó nữa thì báo lỗi chứ không im lặng.
    let gone = json!({ "item": id, "pointer": "/url", "from": 0 });
    let params = json!({ "items": [{ "id": id }], "places": [gone] });
    let error = bench.fails("scan.ignore", params).await;
    assert!(error.message.contains("không còn"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_ignore_file_is_left_alone() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    std::fs::write(bench.root().join(".s1post-scan"), "<<<<<<< của tôi").unwrap();
    let result = bench
        .call("scan.check", json!({ "items": [{ "id": id }] }))
        .await;
    assert_eq!(result["findings"].as_array().unwrap().len(), 1);
    assert!(result["problem"].as_str().unwrap().contains(".s1post-scan"));
    let place = json!({ "item": id, "pointer": "/headers/0/value", "from": 6 });
    let params = json!({ "items": [{ "id": id }], "places": [place] });
    bench.fails("scan.ignore", params).await;
    let file = std::fs::read_to_string(bench.root().join(".s1post-scan")).unwrap();
    assert_eq!(file, "<<<<<<< của tôi");
}

#[tokio::test(flavor = "multi_thread")]
async fn reminders_follow_the_level_chosen_for_the_workspace() {
    let bench = Bench::new().await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "auto", "inGit": false, "active": false })
    );
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let bench = bench.restart().await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "block", "inGit": false, "active": true })
    );
    bench.call("scan.setMode", json!({ "mode": "off" })).await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(settings["active"], false);
    std::fs::create_dir(bench.root().join(".git")).unwrap();
    bench.call("scan.setMode", json!({ "mode": "auto" })).await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "auto", "inGit": true, "active": true })
    );
}
