mod support;

use std::{fs, path::Path};

use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use support::{Bench, heard};

const TOKEN: &str = "bi-mat-rat-dai-9";

/// Một lần chạy có đủ: đạt, hỏng, không gửi được, body nhị phân, bí mật ở khắp nơi.
async fn ran(bench: &Bench, server: &Server) -> Value {
    server.reply(
        "/vao",
        Reply::json(&json!({ "token": TOKEN, "chào": "=1+1" })),
    );
    server.reply(
        "/anh",
        Reply::new(200)
            .body(vec![0xff, 0, 1])
            .header("Content-Type", "image/png"),
    );
    let shop = bench
        .add(
            None,
            json!({ "kind": "collection", "name": "Cửa hàng <b>" }),
        )
        .await;
    let folder = bench
        .add(
            Some(&shop),
            json!({ "kind": "folder", "name": "Đơn, \"mới\"" }),
        )
        .await;
    let after = "pm.collectionVariables.set('token', pm.response.json().token); pm.test('đăng nhập', () => {}); console.log('nhận', pm.response.json().token)";
    for doc in [
        json!({
            "name": "Vào", "method": "POST", "url": server.url("/vao?q=1&token={{token}}"),
            "body": { "type": "json", "text": "{\"password\": \"hunter2-abc\"}" },
            "scripts": { "afterResponse": after },
        }),
        json!({
            "name": "Ảnh", "method": "GET", "url": server.url("/anh"),
            "headers": [{ "name": "Authorization", "value": "Bearer {{token}}" }],
            "scripts": { "afterResponse": "pm.test('mã', () => pm.response.to.have.status(201))" },
        }),
        json!({ "name": "Đứt", "method": "GET", "url": "http://127.0.0.1:1/" }),
    ] {
        let mut doc = doc;
        doc["kind"] = "request".into();
        bench.add(Some(&folder), doc).await;
    }
    let mut events = bench.app.events();
    let config = json!({ "iterations": 2 });
    let entry = bench
        .call("run.start", json!({ "targets": [shop], "config": config }))
        .await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::RunEnded { .. })
    })
    .await;
    entry["id"].clone()
}

async fn export(bench: &Bench, run: &Value, format: &str) -> String {
    let path = bench.dir().join(format!("ra.{format}"));
    let params = json!({ "run": run, "format": format, "path": path });
    bench.call("run.export", params).await;
    fs::read_to_string(path).unwrap()
}

#[tokio::test]
async fn every_file_tells_the_same_story_without_secrets() {
    let server = Server::start();
    let bench = Bench::new().await;
    let run = ran(&bench, &server).await;
    for format in ["json", "junit", "html", "csv", "har"] {
        let text = export(&bench, &run, format).await;
        assert!(!text.contains(TOKEN), "{format}: {text}");
        assert!(!text.contains("hunter2-abc"), "{format}");
        assert!(text.contains("Ảnh"), "{format}");
    }
    let junit = export(&bench, &run, "junit").await;
    assert!(
        junit.contains("tests=\"6\" failures=\"2\" errors=\"2\""),
        "{junit}"
    );
    assert!(junit.contains("classname=\"Cửa hàng &lt;b&gt;.Đơn, &quot;mới&quot;.Ảnh (vòng 2)\""));
    assert!(junit.contains("type=\"ECONNREFUSED\""));

    let csv = export(&bench, &run, "csv").await;
    assert_eq!(csv.lines().count(), 7);
    assert!(
        csv.lines()
            .nth(1)
            .unwrap()
            .starts_with("1,\"Cửa hàng <b> / Đơn, \"\"mới\"\"\",Vào,POST,")
    );

    let har: Value = serde_json::from_str(&export(&bench, &run, "har").await).unwrap();
    let entries = har["log"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 6);
    assert_eq!(entries[1]["response"]["content"]["encoding"], "base64");
    assert_eq!(
        entries[0]["request"]["queryString"][0],
        json!({ "name": "q", "value": "1" })
    );
    assert_eq!(entries[2]["response"]["status"], 0);

    let html = export(&bench, &run, "html").await;
    assert!(html.starts_with("<!doctype html>"));
    assert!(!html.contains("Cửa hàng <b>"));
    let (_, data) = html.split_once("id=\"data\">").unwrap();
    let data: Value = serde_json::from_str(data.split_once("</script>").unwrap().0).unwrap();
    assert_eq!(data["items"].as_array().unwrap().len(), 6);
    assert_eq!(data["runs"][0]["failures"], 4);
}

#[tokio::test]
async fn an_exported_run_opens_again_just_the_same() {
    let server = Server::start();
    let bench = Bench::new().await;
    let run = ran(&bench, &server).await;
    export(&bench, &run, "json").await;
    let path = bench.dir().join("ra.json");

    let other = Bench::new().await;
    let entry = other.call("run.import", json!({ "path": path })).await;
    let mut old = bench.call("run.open", json!({ "run": run })).await;
    let new = other.call("run.open", json!({ "run": entry["id"] })).await;
    old["entry"]["id"] = entry["id"].clone();
    assert_eq!(new, old);
    for seq in 0..6 {
        let open = async |bench: &Bench, run: &Value| {
            let mut view = bench
                .call("run.item", json!({ "run": run, "seq": seq }))
                .await;
            let id = view["report"]["id"].take();
            let text = match view["report"]["response"].is_null() {
                true => Value::Null,
                false => bench.call("response.text", json!({ "id": id })).await,
            };
            (view, text)
        };
        assert_eq!(open(&other, &entry["id"]).await, open(&bench, &run).await);
    }
}

fn save(dir: &Path, name: &str, value: &Value) -> Value {
    let path = dir.join(name);
    fs::write(&path, value.to_string()).unwrap();
    json!({ "path": path })
}

#[tokio::test]
async fn a_dropped_file_has_no_path_so_its_text_is_enough() {
    let server = Server::start();
    let bench = Bench::new().await;
    let run = ran(&bench, &server).await;
    let text = export(&bench, &run, "json").await;
    let entry = bench.call("run.import", json!({ "text": text })).await;
    assert_eq!(entry["counts"]["done"], 6);
    let error = bench.fails("run.import", json!({})).await;
    assert!(error.message.contains("file"), "{}", error.message);
}

#[tokio::test]
async fn a_file_with_impossible_numbers_still_opens() {
    let bench = Bench::new().await;
    let text = json!({
        "format": "s1post-run",
        "items": [{ "name": "A", "method": "GET" }],
        "results": [{ "row": { "item": 9, "tests": 1, "passed": 5 } }],
    });
    let params = json!({ "text": text.to_string() });
    let entry = bench.call("run.import", params).await;
    assert_eq!(entry["counts"]["testsFailed"], 0);
    export(&bench, &entry["id"], "html").await;
}

#[tokio::test]
async fn results_of_newman_open_without_their_secrets() {
    let bench = Bench::new().await;
    let execution = |iteration: u32, error: Value| {
        json!({
            "cursor": { "position": 0, "iteration": iteration },
            "item": { "id": "r1", "name": "Xem đơn" },
            "request": {
                "method": "GET",
                "url": { "protocol": "https", "host": ["a", "vn"], "path": ["don"], "query": [{ "key": "token", "value": TOKEN }] },
                "header": [{ "key": "Authorization", "value": format!("Bearer {TOKEN}") }],
            },
            "response": {
                "code": 200, "status": "OK", "responseTime": 120, "responseSize": 9,
                "header": [{ "key": "Content-Type", "value": "application/json" }],
                "stream": { "type": "Buffer", "data": format!("[\"{TOKEN}\"]").as_bytes() },
            },
            "assertions": [{ "assertion": "mã", "skipped": false, "error": error }],
        })
    };
    let broken = json!({ "name": "AssertionError", "message": "expected 200" });
    let file = json!({
        "collection": {
            "info": { "name": "Kho" },
            "item": [{ "name": "Đơn", "item": [{ "id": "r1", "name": "Xem đơn", "request": {} }] }],
        },
        "environment": { "name": "dev", "values": [{ "key": "t", "value": TOKEN, "type": "secret" }] },
        "run": {
            "timings": { "started": 1_735_787_045_678_i64, "completed": 1_735_787_046_678_i64 },
            "executions": [execution(0, Value::Null), execution(1, broken)],
        },
    });
    let entry = bench
        .call("run.import", save(&bench.dir(), "newman.json", &file))
        .await;
    assert_eq!(entry["source"], "newman");
    assert_eq!(entry["name"], "Kho");
    assert_eq!(entry["environmentName"], "dev");
    assert_eq!(entry["elapsed"], 1000.0);
    assert_eq!(entry["counts"]["failed"], 1);
    let opened = bench.call("run.open", json!({ "run": entry["id"] })).await;
    assert_eq!(opened["items"][0]["path"], json!(["Kho", "Đơn"]));
    let view = bench
        .call("run.item", json!({ "run": entry["id"], "seq": 1 }))
        .await;
    assert_eq!(view["report"]["tests"][0]["message"], "expected 200");
    let text = bench
        .call("response.text", json!({ "id": view["report"]["id"] }))
        .await;
    assert_eq!(text["text"], "[\"****\"]");
    assert!(!format!("{opened}{view}").contains(TOKEN));
}

#[tokio::test]
async fn results_of_postman_become_rounds() {
    let bench = Bench::new().await;
    let file = json!({
        "id": "x", "name": "Kho", "timestamp": "2025-01-02T03:04:05.678Z", "collection_id": "c",
        "totalPass": 3, "totalFail": 1, "totalTime": 90,
        "results": [
            { "id": "a", "name": "Một", "url": "http://a.vn/1", "time": 12, "times": ["10", "12"],
              "responseCode": { "code": 200, "name": "OK" }, "allTests": [{ "đủ": true }, { "đủ": false }] },
            { "id": "b", "name": "Hai", "url": "http://a.vn/2", "times": ["30", "38"],
              "responseCode": { "code": 404, "name": "Not Found" }, "allTests": [{ "thiếu": true }, { "thiếu": true }] },
        ],
    });
    let entry = bench
        .call("run.import", save(&bench.dir(), "postman.json", &file))
        .await;
    assert_eq!(
        (entry["source"].as_str(), entry["at"].as_i64()),
        (Some("postman"), Some(1_735_787_045_678))
    );
    let params = json!({ "run": entry["id"], "from": 0, "limit": 10 });
    let rows = bench.call("run.rows", params).await;
    let seen: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["iteration"].as_u64().unwrap(),
                row["item"].as_u64().unwrap(),
                row["outcome"].as_str().unwrap(),
                row["elapsed"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (0, 0, "passed", 10.0),
            (0, 1, "passed", 30.0),
            (1, 0, "failed", 12.0),
            (1, 1, "passed", 38.0)
        ]
    );
}

#[tokio::test]
async fn a_file_of_something_else_is_refused() {
    let bench = Bench::new().await;
    for (name, text, reason) in [
        ("a.json", "{\"info\": {}}", "không phải file kết quả chạy"),
        ("b.json", "<xml>", "không phải JSON"),
        ("c.json", "", "không phải JSON"),
        (
            "d.json",
            "{\"format\": \"s1post-run\", \"results\": 5}",
            "không phải JSON",
        ),
    ] {
        let path = bench.dir().join(name);
        fs::write(&path, text).unwrap();
        let error = bench.fails("run.import", json!({ "path": path })).await;
        assert!(error.message.contains(reason), "{name}: {}", error.message);
    }
    assert_eq!(bench.call("run.list", json!({})).await, json!([]));
}
