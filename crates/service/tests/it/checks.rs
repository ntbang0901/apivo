use serde_json::{Value, json};

use s1post_testkit::{Reply, Server};

use crate::support::{
    Bench, request,
    runs::{item, run},
};

fn row(check: &str, path: &str, op: &str, value: &str) -> Value {
    json!({ "check": check, "path": path, "is": op, "value": value, "name": "", "enabled": true })
}

/// The server returns a list of books, and the request with a Tests table sits in a folder that has
/// one too.
async fn shop(bench: &Bench, server: &Server) -> (String, String, Value) {
    server.reply(
        "/sach",
        Reply::json(&json!({ "total": 2, "items": [{ "id": 1, "tên": "Số đỏ" }] })),
    );
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let folder = json!({
        "kind": "folder", "name": "Đơn",
        "checks": [row("status", "", "equals", "200")],
    });
    let folder = bench.add(Some(&collection), folder).await;
    let mut doc = request("Xem", server.url("/sach"));
    doc["checks"] = json!([row("json", "$.total", "equals", "3")]);
    doc["scripts"] =
        json!({ "afterResponse": "pm.test('tự viết', () => pm.expect(1).to.eql(2));" });
    let id = bench.add(Some(&folder), doc.clone()).await;
    (folder, id, doc)
}

#[tokio::test(flavor = "multi_thread")]
async fn rows_of_the_folder_and_the_request_are_reported_as_checks() {
    let bench = Bench::new().await;
    let server = Server::start();
    let (folder, id, doc) = shop(&bench, &server).await;
    let report = bench.send(json!({ "doc": doc, "item": id })).await;
    let tests = report["tests"].as_array().unwrap();
    let seen: Vec<_> = tests
        .iter()
        .map(|test| {
            (
                test["name"].as_str().unwrap(),
                test["state"].as_str().unwrap(),
                test["check"] == true,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("Status code equals 200", "passed", true),
            ("tự viết", "failed", false),
            ("$.total equals 3", "failed", true),
        ]
    );
    assert_eq!(tests[0]["ownerId"], json!(folder));
    assert_eq!(tests[2]["message"], "got 2");
    assert_eq!(tests[2]["line"], Value::Null);
    assert_ne!(tests[1]["line"], Value::Null);

    let params = json!({ "report": report, "request": { "doc": doc, "item": id } });
    let again = bench.call("request.retest", params).await;
    assert_eq!(again["tests"][2]["message"], "got 2");
}

#[tokio::test(flavor = "multi_thread")]
async fn each_result_says_which_row_it_came_from() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply("/", Reply::json(&json!({ "a": 1 })));
    let environment = json!({ "kind": "environment", "name": "Thử", "variables": [
        { "name": "kin", "value": "chuoi-rat-kin-91", "secret": true },
    ] });
    let environment = bench.add(None, environment).await;
    let set =
        json!({ "scope": environment, "name": "kin", "value": "chuoi-rat-kin-91", "secret": true });
    bench.call("variables.set", set).await;
    let long = "x".repeat(70);
    let rows = json!([
        // The test name holds a secret so is masked and no longer matches.
        row("body", "", "contains", "chuoi-rat-kin-91"),
        // Two rows share a name because long values are cut.
        row("json", "$.a", "notEquals", &format!("{long}1")),
        row("json", "$.a", "equals", &format!("{long}2")),
        // A half-written row runs as a skipped test.
        row("header", "", "exists", ""),
    ]);
    let mut doc = request("Xem", server.url("/"));
    doc["checks"] = rows.clone();
    let described = bench
        .call("check.describe", json!({ "rows": rows, "examples": [] }))
        .await;
    let keys: Vec<_> = (0..4).map(|at| described[at]["key"].clone()).collect();
    assert!(keys.iter().all(|key| key.is_string()), "{described}");

    let request = json!({ "doc": doc, "environment": environment });
    let sent = bench.send(request.clone()).await;
    let params = json!({ "request": request, "report": sent });
    let again = bench.call("request.retest", params).await;
    for report in [sent, again] {
        let tests = report["tests"].as_array().unwrap();
        let found: Vec<_> = tests.iter().map(|test| test["row"].clone()).collect();
        assert_eq!(found, keys, "{report}");
        assert!(tests.iter().all(|test| test["check"] == true), "{report}");
        let states: Vec<_> = tests.iter().map(|test| test["state"].clone()).collect();
        assert_eq!(states, ["failed", "passed", "failed", "skipped"]);
        assert!(!tests[0]["name"].to_string().contains("chuoi-rat-kin-91"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_block_edited_by_hand_is_a_script_and_not_a_table() {
    let bench = Bench::new().await;
    let server = Server::start();
    let row = json!([row("status", "", "equals", "200")]);
    let example =
        json!({ "id": "v1", "name": "Đủ", "response": { "status": 200, "body": "{\"a\":1}" } });
    server.reply("/", Reply::json(&json!({ "a": 1 })));
    let mut doc = request("Xem", server.url("/"));
    doc["examples"] = json!([example]);
    doc["checks"] = json!([{ "check": "example", "path": "Đủ" }]);
    let report = bench.send(json!({ "doc": doc })).await;
    assert_eq!(report["tests"][0]["state"], "passed", "{report}");
    assert_eq!(report["tests"][0]["check"], true, "{report}");

    // A generated block later edited in Postman.
    let edited = format!(
        "// s1post:checks:begin\n// s1post:checks:rows {row}\n\
         pm.test('Mã trạng thái bằng 200', () => {{}});\n// s1post:checks:end"
    );
    doc["checks"] = json!([]);
    doc["scripts"] = json!({ "afterResponse": edited });
    let report = bench.send(json!({ "doc": doc })).await;
    let test = &report["tests"][0];
    assert_eq!(test["check"], false, "{report}");
    assert_eq!(test["row"], Value::Null, "{report}");
}

#[tokio::test(flavor = "multi_thread")]
async fn rows_stay_with_their_level_when_names_repeat() {
    let bench = Bench::new().await;
    let server = Server::start();
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Đơn" }))
        .await;
    let rows = json!([row("status", "", "equals", "200")]);
    let folder = json!({ "kind": "folder", "name": "Đơn", "checks": rows });
    let folder = bench.add(Some(&shop), folder).await;
    let mut doc = request("Đơn", server.url("/"));
    doc["checks"] = rows;
    let id = bench.add(Some(&folder), doc.clone()).await;
    let report = bench.send(json!({ "doc": doc, "item": id })).await;
    let owners: Vec<_> = report["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["ownerId"].clone())
        .collect();
    assert_eq!(owners, [json!(folder), json!(id)], "{report}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_run_checks_the_rows_of_every_level() {
    let bench = Bench::new().await;
    let server = Server::start();
    let (folder, _, _) = shop(&bench, &server).await;
    let opened = run(&bench, json!({ "targets": [folder], "config": {} })).await;
    let view = item(&bench, &opened, 0).await;
    let seen: Vec<_> = view["report"]["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| {
            (
                test["name"].clone(),
                test["state"].clone(),
                test["check"].clone(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (
                json!("Status code equals 200"),
                json!("passed"),
                json!(true)
            ),
            (json!("tự viết"), json!("failed"), json!(false)),
            (json!("$.total equals 3"), json!("failed"), json!(true)),
        ],
        "{view}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_is_found_and_replaced_by_the_search() {
    let bench = Bench::new().await;
    let server = Server::start();
    let (_, id, _) = shop(&bench, &server).await;
    let query =
        json!({ "text": "$.total", "case": false, "marks": false, "word": false, "regex": false });
    let params =
        json!({ "search": "tim", "scope": { "query": query, "filter": {}, "drafts": [] } });
    let found = bench.call("search.find", params).await;
    let text = found.to_string();
    assert!(text.contains("/checks/0/path"), "{text}");
    assert!(text.contains(&id));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_offers_paths_and_a_ready_table() {
    let bench = Bench::new().await;
    let server = Server::start();
    let (_, id, doc) = shop(&bench, &server).await;
    let report = bench.send(json!({ "doc": doc, "item": id })).await;
    let paths = bench
        .call("check.paths", json!({ "id": report["id"] }))
        .await;
    let paths: Vec<_> = paths
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            format!(
                "{}:{}",
                one["path"].as_str().unwrap(),
                one["kind"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        paths,
        [
            "$:object",
            "$.total:integer",
            "$.items:array",
            "$.items[0]:object",
            "$.items[0].id:integer",
            "$.items[0].tên:string",
        ]
    );
    let params = json!({
        "id": report["id"], "status": 200, "elapsed": 12.0,
        "contentType": "application/json; charset=utf-8",
    });
    let rows = bench.call("check.fromResponse", params).await;
    let described = bench
        .call("check.describe", json!({ "rows": rows, "examples": [] }))
        .await;
    let titles: Vec<_> = described
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        [
            "Status code equals 200",
            "Time is under 500 ms",
            "Header Content-Type contains application/json",
            "$.total has type integer",
            "$.items has type array",
        ]
    );
    let script = bench
        .call("check.script", json!({ "rows": rows, "examples": [] }))
        .await;
    let script = script.as_str().unwrap();
    assert!(
        script.contains("pm.test(\"Status code equals 200\""),
        "{script}"
    );
    assert!(!script.contains("s1post:checks"));
}
