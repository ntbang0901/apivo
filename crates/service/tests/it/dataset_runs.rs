//! Runs a collection with data from a dataset view.

use std::fs;

use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{
    Bench, request,
    runs::{item, rows, run},
};

/// The dataset has two customers with a score above 5; the `password` column must be masked when
/// shown.
async fn customers(bench: &Bench) -> String {
    let data = bench.root().join("datasets/files");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join("khach.csv"),
        "ma,password,diem\n007,Kx9-mua-thu,10\n008,Zt4-mua-dong,30\n009,x,1\n",
    )
    .unwrap();
    let doc = json!({ "kind": "dataset", "name": "Khách", "sources": [
        { "id": "s1", "name": "khach", "kind": "file", "path": "datasets/files/khach.csv" }
    ], "views": [
        { "id": "v1", "name": "giỏi", "query": "SELECT * FROM khach WHERE diem > ? ORDER BY diem" }
    ] });
    bench.add(None, doc).await
}

async fn shop(bench: &Bench, server: &Server, runs: Value) -> String {
    let doc = json!({ "kind": "collection", "name": "Cửa hàng", "runs": runs });
    let shop = bench.add(None, doc).await;
    let get = request("Xem", server.url("/k/{{ma}}"));
    bench.add(Some(&shop), get).await;
    shop
}

fn from_view(dataset: &str, above: &str) -> Value {
    json!({ "dataset": dataset, "view": "v1", "params": [above] })
}

#[tokio::test]
async fn each_row_of_the_view_is_one_iteration_and_extra_ones_follow_the_choice() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    for (beyond, trail, laps) in [
        ("last", "/k/007 /k/008 /k/008 /k/008 /k/008", 5),
        ("loop", "/k/007 /k/008 /k/007 /k/008 /k/007", 5),
        ("stop", "/k/007 /k/008", 2),
    ] {
        let server = Server::start();
        let shop = shop(&bench, &server, json!([])).await;
        let config = json!({ "rows": from_view(&id, "5"), "beyond": beyond, "iterations": 5 });
        let opened = run(&bench, json!({ "targets": [shop], "config": config })).await;
        assert_eq!(server.trail(), trail);
        assert_eq!(opened["setup"]["iterations"], laps);
    }
}

#[tokio::test]
async fn results_show_the_row_of_each_iteration_with_secrets_hidden() {
    let server = Server::start();
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let shop = shop(&bench, &server, json!([])).await;
    let config = json!({ "rows": from_view(&id, "5"), "threads": 2 });
    let opened = run(&bench, json!({ "targets": [shop], "config": config })).await;

    assert_eq!(rows(&bench, &opened).await.len(), 2);
    let mut seen: Vec<String> = vec![];
    for seq in 0..2 {
        let view = item(&bench, &opened, seq).await;
        let data = view["data"].as_array().unwrap();
        assert_eq!(data[1]["name"], "password");
        let password = data[1]["value"].as_str().unwrap();
        assert!(!password.contains("mua"), "{password}");
        seen.push(data[0]["value"].as_str().unwrap().to_owned());
    }
    seen.sort();
    assert_eq!(seen, ["007", "008"]);
}

#[tokio::test]
async fn a_view_that_cannot_give_rows_stops_the_run_before_anything_is_sent() {
    let server = Server::start();
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let shop = shop(&bench, &server, json!([])).await;
    let start = |config: Value| {
        let params = json!({ "targets": [shop], "config": config });
        bench.fails("run.start", params)
    };

    let none = start(json!({ "rows": from_view(&id, "100") })).await;
    assert_eq!(none.message, "view “giỏi” không trả về dòng nào");
    let both = start(json!({ "rows": from_view(&id, "5"), "data": "a.csv" })).await;
    assert!(
        both.message.contains("file hoặc dataset"),
        "{}",
        both.message
    );
    let gone = start(json!({ "rows": from_view("không-có", "5") })).await;
    assert_eq!(
        gone.message,
        "the dataset chosen for this run no longer exists"
    );
    assert_eq!(server.trail(), "");
}

#[tokio::test]
async fn removing_a_view_names_the_saved_runs_and_the_ci_command_reads_the_dataset() {
    let server = Server::start();
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let saved = json!({ "name": "Đêm", "rows": from_view(&id, "5"), "beyond": "loop" });
    let shop = shop(&bench, &server, json!([saved])).await;

    let usage = bench
        .call("dataset.usage", json!({ "id": id, "part": "v1" }))
        .await;
    assert_eq!(usage["runs"], json!(["Cửa hàng / Đêm"]));

    let config = json!({ "rows": from_view(&id, "5"), "beyond": "loop", "iterations": 4 });
    let params = json!({ "targets": [shop], "config": config });
    let command = bench.call("run.command", params).await;
    let command = command["command"].as_str().unwrap();
    let flags = [
        "--iteration-data-dataset datasets/",
        "--iteration-data-view",
        "--iteration-data-param 5",
        "--when-rows-end loop",
        "-n 4",
    ];
    for flag in flags {
        assert!(command.contains(flag), "{flag}: {command}");
    }
}

#[tokio::test]
async fn scripts_ask_the_datasets_of_the_workspace_and_each_question_reaches_the_console() {
    let server = Server::start();
    let bench = Bench::new().await;
    customers(&bench).await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let script = "const khach = pm.datasets('khách');
const best = await (await khach.executeView('giỏi', [pm.response.code - 195])).toArray();
pm.test('từ view', () => pm.expect(best.map((row) => row.ma)).to.eql(['007', '008']));
await khach.executeQuery('SELECT ma FROM khach WHERE password = ?', ['Zt4-mua-dong']);
await khach.executeQuery('SELECT khong_co FROM khach').catch(() => {});";
    let doc = json!({ "kind": "request", "name": "Hỏi", "method": "GET", "url": server.url("/"),
        "scripts": { "afterResponse": script } });
    let id = bench.add(Some(&shop), doc.clone()).await;
    let report = bench.send(json!({ "doc": doc, "item": id })).await;
    assert_eq!(report["scriptErrors"], json!([]), "{report}");
    assert_eq!(report["tests"][0]["state"], "passed", "{report}");

    let console = bench.call("console.list", json!({})).await;
    let lines = console.as_array().unwrap().iter();
    let asked: Vec<&Value> = lines
        .map(|line| &line["body"])
        .filter(|body| body["type"] == "query")
        .collect();
    assert_eq!(asked.len(), 3);
    assert_eq!(asked[0]["dataset"], "Khách");
    assert_eq!(
        asked[0]["sql"],
        "SELECT * FROM khach WHERE diem > ? ORDER BY diem"
    );
    assert_eq!(asked[0]["rows"], 2);
    assert!(asked[1]["rows"] == 1, "{}", asked[1]);
    assert!(asked[2]["rows"].is_null());
    assert!(asked[2]["error"].as_str().unwrap().contains("khong_co"));
    assert_eq!(server.requests().len(), 1);
}
