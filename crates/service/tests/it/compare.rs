use std::fs;

use s1post_service::ErrorCode;
use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn saved_request(bench: &Bench) -> (String, Value) {
    let shop = json!({ "kind": "collection", "name": "Cửa hàng" });
    let shop = bench.add(None, shop).await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let view = bench.call("item.read", json!({ "id": id })).await;
    (id, view)
}

/// Sửa thẳng vào file như một trình soạn thảo khác.
fn rewrite(view: &Value, from: &str, to: &str) {
    let path = view["path"].as_str().unwrap();
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains(from));
    fs::write(path, text.replace(from, to)).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn edits_in_the_app_and_in_the_file_are_joined_at_once() {
    let bench = Bench::new().await;
    let (id, view) = saved_request(&bench).await;
    rewrite(&view, "http://a.test", "http://b.test/🍀");
    let mut mine = view["doc"].clone();
    mine["method"] = json!("POST");
    let params = json!({ "id": id, "base": view["doc"], "mine": mine });
    let result = bench.call("item.reconcile", params).await;
    assert_eq!(result["conflicts"], json!([]));
    assert_eq!(result["doc"]["method"], "POST");
    assert_eq!(result["doc"]["url"], "http://b.test/🍀");
    assert_eq!(result["theirs"]["method"], "GET");

    let params = json!({ "id": id, "doc": result["doc"], "revision": result["revision"] });
    bench.call("item.save", params).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_broken_meanwhile_says_why() {
    let bench = Bench::new().await;
    let (id, view) = saved_request(&bench).await;
    rewrite(&view, "url: http://a.test", "url: [http://a.test");
    let params = json!({ "id": id, "base": view["doc"], "mine": view["doc"] });
    let error = bench.fails("item.reconcile", params).await;
    assert_eq!(error.code, ErrorCode::Refused);
}

#[tokio::test(flavor = "multi_thread")]
async fn secrets_typed_into_a_request_stay_covered_until_asked_for() {
    let bench = Bench::new().await;
    let mut mine = request("Đăng nhập", "http://a.test/?api_key=khoa-rat-dai-1");
    mine["auth"] = json!({ "type": "basic", "username": "an", "password": "mat-khau-1" });
    mine["headers"] = json!([
        { "name": "Authorization", "value": "Bearer the-rat-dai-1" },
        { "name": "X-Client", "value": "s1post" },
        { "name": "X-Token", "value": "{{token}}" }
    ]);
    mine["body"] = json!({ "type": "json", "text": "{\"password\": \"mat-khau-2\"}" });
    let theirs = request("Đăng nhập", "http://a.test");
    let compare = async |reveal| {
        let params = json!({ "mine": mine, "theirs": theirs, "reveal": reveal });
        bench.call("item.compare", params).await
    };
    let covered = compare(false).await;
    let text = covered["mine"].as_str().unwrap();
    for secret in [
        "khoa-rat-dai-1",
        "mat-khau-1",
        "the-rat-dai-1",
        "mat-khau-2",
    ] {
        assert!(!text.contains(secret), "{text}");
    }
    assert!(text.contains("s1post") && text.contains("{{token}}") && text.contains("an"));
    assert_eq!(covered["hidden"], true);
    let open = compare(true).await;
    assert!(open["mine"].as_str().unwrap().contains("mat-khau-1"));
    assert_eq!(open["theirs"], covered["theirs"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn secrets_typed_into_a_grpc_item_stay_covered_too() {
    let bench = Bench::new().await;
    let mine = json!({
        "kind": "grpc", "name": "Đơn", "url": "localhost:1",
        "auth": { "type": "bearer", "token": "the-rat-dai-1" },
        "metadata": [
            { "name": "authorization", "value": "Bearer the-rat-dai-2" },
            { "name": "cookie", "value": "phien=the-rat-dai-3" },
            { "name": "x-nguon", "value": "s1post" },
        ],
        "messages": [{ "name": "Vào", "text": "{\"password\": \"mat-khau-2\"}" }],
    });
    let theirs = json!({ "kind": "grpc", "name": "Đơn", "url": "localhost:1" });
    let params = json!({ "mine": mine, "theirs": theirs, "reveal": false });
    let covered = bench.call("item.compare", params).await;
    let text = covered["mine"].as_str().unwrap();
    for secret in [
        "the-rat-dai-1",
        "the-rat-dai-2",
        "the-rat-dai-3",
        "mat-khau-2",
    ] {
        assert!(!text.contains(secret), "{text}");
    }
    for shown in ["s1post", "Vào", "Bearer ****"] {
        assert!(text.contains(shown), "{text}");
    }
}
