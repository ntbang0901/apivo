//! Code mock sources: workspace datasets, and files allowed to be read to generate code.

use std::{fs, time::Duration};

use serde_json::{Value, json};

use crate::{
    mock::{http, save, start},
    support::Bench,
};

async fn make(bench: &Bench, from: Value) -> String {
    let made = bench.call("mock.make", json!({ "from": from })).await;
    made["mock"].as_str().unwrap().into()
}

async fn doc(bench: &Bench, mock: &str) -> Value {
    bench.call("item.read", json!({ "id": mock })).await["doc"].clone()
}

async fn until(port: u64, path: &str, wanted: &str) -> String {
    let mut last = String::new();
    for _ in 0..400 {
        last = http(port, "GET", path, &[], "").await.1;
        if last.contains(wanted) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the mock did not switch to {wanted}: {last}");
}

fn source(name: &str, path: &str) -> Value {
    json!({ "id": format!("n-{name}"), "name": name, "kind": "file", "path": path })
}

async fn shop_data(bench: &Bench) -> String {
    fs::write(bench.root().join("khach.csv"), "id,ten\n1,An\n2,Bình\n").unwrap();
    fs::write(bench.root().join("don.csv"), "ma,tong\nA1,15\n").unwrap();
    let dataset = json!({ "kind": "dataset", "name": "Cửa hàng",
        "sources": [source("khach", "khach.csv")] });
    bench.add(None, dataset).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mock_made_from_a_dataset_follows_it() {
    let bench = Bench::new().await;
    let dataset = shop_data(&bench).await;
    let mock = make(&bench, json!({ "type": "dataset", "id": dataset })).await;
    let made = doc(&bench, &mock).await;
    assert_eq!(made["name"], "Cửa hàng");
    assert_eq!(made["from"]["kind"], "dataset");
    assert_eq!(made["from"]["ref"], dataset.as_str());
    // A dataset is not a collection `pm.mock` can take examples from.
    assert_eq!(made["collection"], Value::Null, "{made}");

    let (port, _) = start(&bench, &mock).await;
    until(port, "/khach/2", "Bình").await;
    // Adding a source gives the running mock that resource too.
    save(&bench, &dataset, |doc| {
        let sources = doc["sources"].as_array_mut().unwrap();
        sources.push(source("don", "don.csv"));
    })
    .await;
    until(port, "/don", "A1").await;
    bench.call("mock.stop", json!({ "mock": mock })).await;
}

const ASKS: &str = "require('http').createServer(async (req, res) => {
  const found = await pm.datasets('Cửa hàng').executeQuery('SELECT ten FROM khach WHERE id = ?', [Number(req.query.id)]);
  res.end((await found.toArray()).map((row) => row.ten).join());
}).listen(process.env.PORT);";

#[tokio::test(flavor = "multi_thread")]
async fn code_of_a_mock_queries_the_datasets_of_its_workspace() {
    let bench = Bench::new().await;
    shop_data(&bench).await;
    let mock = make(&bench, json!({ "type": "blank" })).await;
    save(&bench, &mock, |doc| {
        doc["scenarios"][0]["code"] = ASKS.into()
    })
    .await;
    let (port, _) = start(&bench, &mock).await;
    until(port, "/?id=2", "Bình").await;
    // After editing the data file the next query sees the new version.
    fs::write(bench.root().join("khach.csv"), "id,ten\n2,Bình Minh\n").unwrap();
    until(port, "/?id=2", "Bình Minh").await;
    bench.call("mock.stop", json!({ "mock": mock })).await;
}

const ASKS_A_VIEW: &str = "require('http').createServer(async (req, res) => {
  const found = await pm.datasets('Cửa hàng').executeView('từ số', [Number(req.query.tu)]);
  res.end((await found.toArray()).map((row) => row.ten).join());
}).listen(process.env.PORT);";

#[tokio::test(flavor = "multi_thread")]
async fn code_of_a_mock_reads_a_view_kept_in_a_dataset() {
    let bench = Bench::new().await;
    let dataset = shop_data(&bench).await;
    save(&bench, &dataset, |doc| {
        let query = "SELECT ten FROM khach WHERE id >= ? ORDER BY id";
        doc["views"] = json!([{ "id": "v1", "name": "từ số", "query": query }]);
    })
    .await;
    let mock = make(&bench, json!({ "type": "blank" })).await;
    save(&bench, &mock, |doc| {
        doc["scenarios"][0]["code"] = ASKS_A_VIEW.into()
    })
    .await;
    let (port, _) = start(&bench, &mock).await;
    until(port, "/?tu=1", "An,Bình").await;
    bench.call("mock.stop", json!({ "mock": mock })).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mock_from_someone_else_cannot_copy_a_private_file_into_its_code() {
    let bench = Bench::new().await;
    let private = bench.root().parent().unwrap().join("rieng.csv");
    fs::write(&private, "id,mat\n1,chi-rieng-may-nay\n").unwrap();
    let mock = make(&bench, json!({ "type": "blank" })).await;
    let code = doc(&bench, &mock).await["scenarios"][0]["code"].clone();
    // Like a mock pulled from someone else's repository: the source points outside the workspace
    // and the stamp matches the code, so the app thinks nobody edited it and regenerates.
    let hash = s1post_mock::code_hash(code.as_str().unwrap(), "");
    save(&bench, &mock, |doc| {
        doc["from"] = json!({ "kind": "rows", "ref": "../rieng.csv", "mode": "stateful",
            "hash": hash, "sync": true });
    })
    .await;
    let state = bench.call("mock.sync", json!({ "mock": mock })).await;
    assert_eq!(state["state"], "failed", "{state}");
    assert!(
        state["message"]
            .as_str()
            .unwrap()
            .contains("outside the workspace"),
        "{state}"
    );
    start(&bench, &mock).await;
    assert_eq!(doc(&bench, &mock).await["scenarios"][0]["code"], code);
    assert!(!bench.files().contains("chi-rieng-may-nay"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_user_picked_outside_the_workspace_keeps_being_followed() {
    let bench = Bench::new().await;
    let picked = bench.root().parent().unwrap().join("hang.csv");
    fs::write(&picked, "id,ten\n1,Táo\n").unwrap();
    let from = json!({ "type": "rows", "paths": [picked.to_str().unwrap()] });
    let mock = make(&bench, from).await;
    fs::write(&picked, "id,ten\n1,Lê\n").unwrap();
    let state = bench.call("mock.sync", json!({ "mock": mock })).await;
    assert_eq!(state["state"], "updated", "{state}");
    let code = doc(&bench, &mock).await["scenarios"][0]["code"].clone();
    assert!(code.as_str().unwrap().contains("Lê"), "{code}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_dataset_is_reported_without_its_id() {
    let bench = Bench::new().await;
    let dataset = shop_data(&bench).await;
    let mock = make(&bench, json!({ "type": "dataset", "id": dataset })).await;
    bench
        .call("item.remove", json!({ "ids": [dataset.as_str()] }))
        .await;
    let state = bench.call("mock.sync", json!({ "mock": mock })).await;
    let message = state["message"].as_str().unwrap();
    assert!(message.contains("source dataset"), "{state}");
    assert!(!message.contains(&dataset), "{state}");
}
