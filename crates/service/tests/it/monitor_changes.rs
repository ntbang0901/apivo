//! The collection changed after the user chose requests for the monitor.

use s1post_local::now;
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn names(changes: &Value, key: &str) -> Vec<String> {
    let all = changes[key].as_array().unwrap().iter();
    all.map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

/// A collection of three requests; returns the collection ID then each request ID.
async fn shop(bench: &Bench, server: &Server) -> (String, Vec<String>) {
    let doc = json!({ "kind": "collection", "name": "Đơn hàng" });
    let shop = bench.add(None, doc).await;
    let mut requests = vec![];
    for name in ["Đăng nhập", "Tạo đơn", "Thanh toán"] {
        let one = request(name, server.url("/don"));
        requests.push(bench.add(Some(&shop), one).await);
    }
    (shop, requests)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_added_next_to_the_picked_ones_is_offered_for_review() {
    let server = Server::start();
    let bench = Bench::new().await;
    let (shop, requests) = shop(&bench, &server).await;
    let picked = &requests[..2];
    let doc = json!({ "name": "Đêm", "targets": picked, "run": { "order": picked } });
    let saved = bench.call("monitor.save", json!({ "doc": doc })).await;
    let id = json!({ "id": saved["id"] });
    // A request present at choosing time but not chosen is not new.
    let changes = bench.call("monitor.changes", id.clone()).await;
    assert_eq!(names(&changes, "added").await, [""; 0]);

    let late = request("Hoàn tiền", server.url("/hoan"));
    bench.add(Some(&shop), late).await;
    bench
        .call("item.remove", json!({ "ids": [requests[1]] }))
        .await;

    let changes = bench.call("monitor.changes", id).await;
    assert_eq!(names(&changes, "added").await, ["Hoàn tiền"]);
    assert_eq!(names(&changes, "removed").await, ["Tạo đơn"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn metrics_still_name_a_request_the_monitor_no_longer_runs() {
    let server = Server::start();
    let bench = Bench::new().await;
    let (shop, requests) = shop(&bench, &server).await;
    let doc = json!({ "name": "Đêm", "targets": [shop] });
    let saved = bench.call("monitor.save", json!({ "doc": doc })).await;
    let monitor = saved["id"].as_str().unwrap();
    bench
        .app
        .run_monitor(&bench.workspace, monitor, String::new(), None)
        .await
        .unwrap();
    let file = bench
        .call("monitor.read", json!({ "id": saved["id"] }))
        .await;
    let mut doc = file["doc"].clone();
    doc["targets"] = json!([requests[0]]);
    let narrowed = json!({ "id": saved["id"], "doc": doc, "revision": file["revision"] });
    bench.call("monitor.save", narrowed).await;

    let span = json!({ "id": saved["id"], "from": 0, "to": now() + 1000, "bins": 1 });
    let metrics = bench.call("monitor.metrics", span).await;
    let mut named: Vec<&str> = metrics["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    named.sort_unstable();
    assert_eq!(named, ["Thanh toán", "Tạo đơn", "Đăng nhập"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_variable_is_only_forgiven_when_a_script_may_set_it() {
    let server = Server::start();
    let bench = Bench::new().await;
    let doc = json!({ "kind": "collection", "name": "Đơn hàng" });
    let shop = bench.add(None, doc).await;
    let asking = json!({
        "kind": "request", "name": "Tạo đơn", "method": "GET",
        "url": server.url("/don?a={{token}}&b={{ma}}"),
        "scripts": { "afterResponse": "pm.environment.set('access_token', pm.environment.get( \"token\" )); pm.variables.set('ma', 2);" },
    });
    bench.add(Some(&shop), asking).await;
    let doc = json!({ "name": "Đêm", "targets": [shop] });
    let saved = bench.call("monitor.save", json!({ "doc": doc })).await;

    let check = bench
        .call("monitor.check", json!({ "id": saved["id"] }))
        .await;

    let unset = check.as_array().unwrap().iter();
    let unset: Vec<&Value> = unset.filter(|one| one["kind"] == "variable").collect();
    assert_eq!(unset.len(), 1, "{check}");
    assert_eq!(unset[0]["names"], json!(["token"]), "{check}");
}
