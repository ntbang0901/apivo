//! Monitor đứng cạnh những phần khác của app: dataset, mock, Git, khu nháp, bản sao lưu.

use std::{fs, sync::Arc};

use s1post_local::{FileKey, now};
use s1post_service::{App, AppEvent, Options, Shell};
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::{
    git::Kit,
    mock::{Shop, save},
    support::{Bench, heard, request},
};

const MINUTE: i64 = 60_000;

fn next_slot() -> i64 {
    (now() / MINUTE + 1) * MINUTE + 1000
}

fn every_minute(name: &str, target: &str, run: &Value) -> Value {
    json!({
        "name": name, "targets": [target], "run": run,
        "schedule": { "cron": "* * * * *", "timezone": "UTC" },
    })
}

async fn monitor(bench: &Bench, doc: Value) -> String {
    let saved = bench.call("monitor.save", json!({ "doc": doc })).await;
    saved["id"].as_str().unwrap().into()
}

/// Lượt mới nhất sau khi đồng hồ tới mốc thứ `slot` kể từ bây giờ.
async fn tick(bench: &Bench, monitor: &str, slot: i64) -> Value {
    let at = next_slot() + (slot - 1) * MINUTE;
    bench.app.tick(at).await.unwrap();
    let params = json!({ "id": monitor, "limit": 1 });
    bench.call("monitor.points", params).await[0].clone()
}

async fn customers(bench: &Bench, path: &str) -> String {
    let doc = json!({ "kind": "dataset", "name": "Khách",
        "sources": [{ "id": "s1", "name": "khach", "kind": "file", "path": path }],
        "views": [{ "id": "v1", "name": "giỏi", "query": "SELECT * FROM khach WHERE diem > ? ORDER BY diem" }] });
    bench.add(None, doc).await
}

async fn shop(bench: &Bench, server: &Server) -> String {
    let doc = json!({ "kind": "collection", "name": "Cửa hàng" });
    let shop = bench.add(None, doc).await;
    let get = request("Xem", server.url("/k/{{ma}}"));
    bench.add(Some(&shop), get).await;
    shop
}

const DATA: &str = "ma,diem\n007,10\n008,30\n009,1\n";

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_takes_its_rows_from_a_dataset() {
    let bench = Bench::new().await;
    let server = Server::start();
    fs::write(bench.root().join("khach.csv"), DATA).unwrap();
    let dataset = customers(&bench, "khach.csv").await;
    let shop = shop(&bench, &server).await;
    let run = json!({ "rows": { "dataset": dataset, "view": "v1", "params": ["5"] } });
    let id = monitor(&bench, every_minute("Khách giỏi", &shop, &run)).await;

    let problems = bench.call("monitor.check", json!({ "id": id })).await;
    assert_eq!(problems, json!([]), "cột của dataset là giá trị của biến");
    let point = tick(&bench, &id, 1).await;
    assert_eq!(point["outcome"], "passed", "{point}");
    assert_eq!(server.trail(), "/k/007 /k/008");

    bench.call("item.remove", json!({ "ids": [dataset] })).await;
    let problems = bench.call("monitor.check", json!({ "id": id })).await;
    assert_eq!(problems[0]["kind"], "data", "{problems}");
    assert_eq!(problems[0]["item"], Value::Null, "không còn gì để mở");
    let point = tick(&bench, &id, 2).await;
    assert_eq!(point["outcome"], "blocked", "{point}");
    assert!(
        point["note"].as_str().unwrap().contains("dataset"),
        "{point}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_data_file_outside_the_workspace_that_nobody_allowed_blocks_the_monitor() {
    let bench = Bench::new().await;
    let server = Server::start();
    let outside = bench.dir().join("ngoai.csv");
    fs::write(&outside, DATA).unwrap();
    let dataset = customers(&bench, &outside.display().to_string()).await;
    let shop = shop(&bench, &server).await;
    let run = json!({ "rows": { "dataset": dataset, "view": "v1", "params": ["5"] } });
    let id = monitor(&bench, every_minute("Khách ngoài", &shop, &run)).await;
    let point = tick(&bench, &id, 1).await;
    assert_eq!(point["outcome"], "blocked", "{point}");
    assert!(server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_runs_against_a_mock_and_says_when_the_mock_is_gone() {
    let shop = Shop::new().await;
    let server = Server::start();
    let env = json!({ "kind": "environment", "name": "Thật",
        "variables": [{ "name": "baseUrl", "value": server.url("/v1") }] });
    let env = shop.bench.add(None, env).await;
    let mock = shop.make().await;
    let run = json!({ "environment": env, "mocks": [{ "url": "{{baseUrl}}", "mock": mock }] });
    let id = monitor(&shop.bench, every_minute("Đơn giả", &shop.collection, &run)).await;
    let point = tick(&shop.bench, &id, 1).await;
    assert_eq!(point["outcome"], "passed", "{point}");
    assert!(server.requests().is_empty());

    let run = json!({ "mocks": [{ "url": "{{baseUrl}}", "mock": mock, "scenario": "hết hàng" }] });
    let doc = json!({ "doc": every_minute("Sai kịch bản", &shop.collection, &run) });
    let problems = shop.bench.call("monitor.check", doc).await;
    assert_eq!(
        (&problems[0]["kind"], &problems[0]["item"]),
        (&json!("mock"), &json!(mock)),
        "{problems}"
    );

    shop.bench
        .call("item.remove", json!({ "ids": [mock] }))
        .await;
    let problems = shop.bench.call("monitor.check", json!({ "id": id })).await;
    assert_eq!(problems[0]["kind"], "mock", "{problems}");
    let point = tick(&shop.bench, &id, 2).await;
    assert_eq!(point["outcome"], "blocked", "{point}");
    assert!(server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_runs_against_a_mock_written_as_code_that_asks_a_dataset() {
    let shop = Shop::new().await;
    fs::write(shop.bench.root().join("khach.csv"), DATA).unwrap();
    let dataset = customers(&shop.bench, "khach.csv").await;
    let code = format!(
        "require('http').createServer(async (req, res) => {{
          const found = await pm.datasets('{dataset}').executeView('v1', ['5']);
          const rows = await found.toArray();
          res.writeHead(rows.length ? 200 : 500);
          res.end(JSON.stringify(rows));
        }}).listen(process.env.PORT);"
    );
    let mock = json!({ "kind": "mock", "name": "Có dữ liệu", "port": 4500, "answers": "code",
        "scenarios": [{ "name": "default", "default": true, "code": code }] });
    let mock = shop.bench.add(None, mock).await;
    save(&shop.bench, &shop.orders, |doc| {
        doc["scripts"] = json!({ "afterResponse":
            "pm.test('có khách', () => pm.expect(pm.response.json()).to.not.be.empty);" });
    })
    .await;
    let env = json!({ "kind": "environment", "name": "Thật",
        "variables": [{ "name": "baseUrl", "value": "http://api.invalid" }] });
    let env = shop.bench.add(None, env).await;
    let run = json!({ "environment": env, "mocks": [{ "url": "{{baseUrl}}", "mock": mock }] });
    let id = monitor(
        &shop.bench,
        every_minute("Đơn giả", &shop.collection, &run),
    )
    .await;
    let point = tick(&shop.bench, &id, 1).await;
    assert_eq!(
        (&point["outcome"], &point["tests"], &point["testsFailed"]),
        (&json!("passed"), &json!(1), &json!(0)),
        "{point}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_what_holds_requests_can_be_watched() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    fs::write(shop.bench.root().join("khach.csv"), DATA).unwrap();
    let dataset = customers(&shop.bench, "khach.csv").await;
    for target in [mock, dataset] {
        let doc = every_minute("Nhầm", &target, &json!({}));
        let error = shop
            .bench
            .fails("monitor.save", json!({ "doc": doc }))
            .await;
        assert!(error.message.contains("collection"), "{}", error.message);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_reading_the_cookies_of_another_site_needs_a_lasting_permission() {
    let bench = Bench::new().await;
    let server = Server::start();
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let mut doc = request("Xem đơn", server.url("/"));
    doc["scripts"] = json!({ "afterResponse":
        "const jar = pm.cookies.jar();
        await jar.set('http://khac.test/', 'phien=1');
        const phien = await jar.get('http://khac.test/', 'phien');
        pm.test('đọc được', () => pm.expect(phien).to.equal('1'));" });
    let item = bench.add(Some(&shop), doc.clone()).await;
    let id = monitor(&bench, every_minute("Phiên", &shop, &json!({}))).await;
    let point = tick(&bench, &id, 1).await;
    assert_eq!(point["outcome"], "blocked", "{point}");
    let note = point["note"].as_str().unwrap();
    assert!(note.contains("cookie của khac.test"), "{note}");

    doc.as_object_mut().unwrap().remove("kind");
    let mut events = bench.app.events();
    let answering = async {
        let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
        let AppEvent::Asked { ask } = heard(&mut events, asked).await else {
            unreachable!()
        };
        let reply = json!({ "id": ask.id, "answer": "always" });
        bench.call("asks.answer", reply).await;
    };
    tokio::join!(bench.send(json!({ "doc": doc, "item": item })), answering);
    let point = tick(&bench, &id, 2).await;
    assert_eq!(point["outcome"], "passed", "{point}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_with_nothing_a_run_can_send_is_not_called_missing() {
    let bench = Bench::new().await;
    let chat = json!({ "kind": "collection", "name": "Trò chuyện" });
    let chat = bench.add(None, chat).await;
    for kind in ["websocket", "grpc"] {
        let doc = json!({ "kind": kind, "name": kind, "url": "localhost:1" });
        let item = bench.add(Some(&chat), doc).await;
        let doc = every_minute("Nhầm", &item, &json!({}));
        bench.fails("monitor.save", json!({ "doc": doc })).await;
    }
    let doc = json!({ "doc": every_minute("Trò chuyện", &chat, &json!({})) });
    let problems = bench.call("monitor.check", doc).await;
    let text = problems[0]["text"].as_str().unwrap();
    assert_eq!(
        (&problems[0]["blocks"], text.contains("HTTP")),
        (&json!(true), true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_process_leaves_the_open_results_of_the_app_alone() {
    let bench = Bench::new().await;
    fs::write(bench.root().join("khach.csv"), DATA).unwrap();
    let dataset = customers(&bench, "khach.csv").await;
    let ask = json!({ "id": dataset, "what": { "view": "giỏi" }, "params": ["5"], "job": "j1" });
    let answer = bench.call("dataset.query", ask).await;
    let dropped = bench.data_dir().join("datasets/dropped");
    fs::create_dir_all(&dropped).unwrap();
    fs::write(dropped.join("vua-tha.csv"), DATA).unwrap();

    let beside = App::start_beside(Options {
        key: Arc::new(FileKey(bench.data_dir().join("key"))),
        data_dir: bench.data_dir(),
        shell: Shell::Off,
        program: None,
        bin_dirs: vec![],
    })
    .unwrap();
    drop(beside);

    assert!(dropped.join("vua-tha.csv").exists());
    let page = json!({ "result": answer["result"], "from": 0, "count": 10,
        "sort": 0, "descending": false, "filter": "" });
    let page = bench.call("dataset.rows", page).await;
    assert_eq!(page["page"].as_array().unwrap().len(), 2, "{page}");
}

#[tokio::test(flavor = "multi_thread")]
async fn opening_the_app_does_not_take_the_rows_of_a_background_run() {
    let bench = Bench::new().await;
    let server = Server::start();
    fs::write(bench.root().join("khach.csv"), DATA).unwrap();
    let dataset = customers(&bench, "khach.csv").await;
    let shop = shop(&bench, &server).await;
    let run = json!({ "delayMs": 1500,
        "rows": { "dataset": dataset, "view": "v1", "params": ["5"] } });
    let id = monitor(&bench, every_minute("Chậm", &shop, &run)).await;
    let options = || Options {
        key: Arc::new(FileKey(bench.data_dir().join("key"))),
        data_dir: bench.data_dir(),
        shell: Shell::Off,
        program: None,
        bin_dirs: vec![],
    };
    let beside = App::start_beside(options()).unwrap();
    let running = {
        let beside = beside.clone();
        tokio::spawn(async move { beside.tick(next_slot()).await })
    };
    while server.requests().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let opened = App::start(options()).unwrap();
    running.await.unwrap().unwrap();
    drop(opened);
    let params = json!({ "id": id, "limit": 1 });
    let point = bench.call("monitor.points", params).await[0].clone();
    assert_eq!(point["outcome"], "passed", "{point}");
    assert_eq!(server.trail(), "/k/007 /k/008");
}

#[tokio::test(flavor = "multi_thread")]
async fn git_offers_the_file_of_a_monitor_like_everything_else_the_app_writes() {
    let kit = Kit::new().await;
    let (shop, _) = kit.committed().await;
    let id = monitor(&kit.bench, every_minute("Còn sống", &shop, &json!({}))).await;
    let status = kit.status().await;
    let change = &status["changes"][0];
    assert_eq!(
        (&change["name"], &change["own"]),
        (&json!("monitors/con-song.yaml"), &json!(true)),
        "{status}"
    );
    let check = json!({ "keys": [change["key"]] });
    let check = kit.bench.call("scan.commit", check).await;
    assert_eq!(
        check["findings"],
        json!([]),
        "ID của monitor không phải khóa"
    );
    let details = json!({ "id": kit.bench.workspace });
    let details = kit.bench.call("workspace.details", details).await;
    assert_eq!(details["changes"], 1, "{details}");
    kit.commit("Thêm monitor").await;
    assert_eq!(kit.status().await["changes"], json!([]));
    assert_eq!(kit.bench.call("monitor.list", json!({})).await[0]["id"], id);
}
