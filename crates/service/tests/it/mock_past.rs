//! Nhật ký, các lần chạy, ví dụ đầu tiên, và mock do chương trình khác chạy.

use std::{sync::Arc, time::Duration};

use s1post_core::Scopes;
use s1post_local::{DATABASE, Db, FileKey, NewMockRun};
use s1post_mock::{CallRecord, Live, Mask, Options, Plan, PortChoice, Watcher, running};
use s1post_store::Workspace;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use tokio::{net::TcpStream, sync::mpsc};

use crate::{
    mock::{Shop, http, rows, start},
    support::{Bench, request},
};

const SPEC: &str = "openapi: 3.0.0
info: {title: Thú cưng, version: '1'}
paths:
  /pets:
    get:
      responses:
        '200':
          description: ok
          content:
            application/json:
              example: [{name: Mực}]
";

#[tokio::test(flavor = "multi_thread")]
async fn a_specification_can_be_given_as_a_link_or_a_file() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply("/openapi.yaml", Reply::text(SPEC));
    let file = bench.dir().join("tai-lieu.yaml");
    std::fs::write(&file, SPEC).unwrap();
    let sources = [
        json!({ "type": "text", "text": server.url("/openapi.yaml") }),
        json!({ "type": "text", "text": file }),
    ];
    for source in sources {
        let from = json!({ "from": { "type": "spec", "source": source } });
        let made = bench.call("mock.make", from).await;
        let mock = made["mock"].as_str().unwrap();
        let (port, _) = start(&bench, mock).await;
        let (_, answer) = http(port, "GET", "/pets", &[], "").await;
        assert!(answer.contains("Mực"), "{source}: {answer}");
    }
}

async fn examples_of(bench: &Bench, id: &str) -> Value {
    let view = bench.call("item.read", json!({ "id": id })).await;
    view["doc"]["examples"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_first_example_comes_from_the_last_send_or_starts_blank() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply("/a", Reply::json(&json!({ "ten": "bản cũ" })));
    server.reply("/a", Reply::json(&json!({ "ten": "bản mới" })));
    let mut doc = request("Xem", server.url("/a"));
    doc["headers"] = json!([{ "name": "Authorization", "value": "Bearer khoa-khong-duoc-chep" }]);
    let collection = json!({ "kind": "collection", "name": "Thử" });
    let collection = bench.add(None, collection).await;
    let sent = bench.add(Some(&collection), doc).await;
    for _ in 0..2 {
        let view = bench.call("item.read", json!({ "id": sent })).await;
        bench
            .send(json!({ "doc": view["doc"], "item": sent }))
            .await;
    }
    bench.call("mock.example", json!({ "request": sent })).await;
    let made = examples_of(&bench, &sent).await;
    assert_eq!(made[0]["response"]["status"], 200, "{made}");
    assert!(made.to_string().contains("bản mới"), "{made}");
    assert!(!made.to_string().contains("khoa-khong-duoc-chep"), "{made}");

    let never = request("Chưa gửi", "{{baseUrl}}/b");
    let never = bench.add(Some(&collection), never).await;
    bench
        .call("mock.example", json!({ "request": never }))
        .await;
    let made = examples_of(&bench, &never).await;
    assert_eq!(made[0]["response"]["status"], 200);
    assert_eq!(made[0]["response"]["body"], "{}");
}

async fn runs(bench: &Bench, mock: &str) -> Vec<Value> {
    let runs = bench.call("mock.runs", json!({ "mock": mock })).await;
    runs.as_array().unwrap().clone()
}

async fn one_run(bench: &Bench, mock: &str) -> i64 {
    let (port, run) = start(bench, mock).await;
    http(port, "GET", "/orders/1", &[], "").await;
    rows(bench, run, 1).await;
    bench.call("mock.stop", json!({ "mock": mock })).await;
    run
}

#[tokio::test(flavor = "multi_thread")]
async fn past_runs_can_be_cleared_removed_brought_back_and_are_limited() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let bench = &shop.bench;
    let first = one_run(bench, &mock).await;
    let second = one_run(bench, &mock).await;

    bench.call("mock.clear", json!({ "run": second })).await;
    let page = json!({ "run": second, "filter": {} });
    assert_eq!(bench.call("mock.calls", page).await["rows"], json!([]));
    let page = json!({ "run": first, "filter": {} });
    assert_eq!(
        bench.call("mock.calls", page).await["rows"][0]["status"],
        200
    );

    bench
        .call("mock.removeRuns", json!({ "ids": [first] }))
        .await;
    assert_eq!(runs(bench, &mock).await.len(), 1);
    bench
        .call("mock.restoreRuns", json!({ "ids": [first] }))
        .await;
    assert_eq!(runs(bench, &mock).await.len(), 2);

    let mut settings = bench.call("settings.get", json!({})).await;
    settings["mocks"]["keep"] = json!(2);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let third = one_run(bench, &mock).await;
    let kept: Vec<i64> = runs(bench, &mock)
        .await
        .iter()
        .filter_map(|run| run["id"].as_i64())
        .collect();
    assert_eq!(kept, [third, second]);
}

/// Mock của một chương trình khác: không ghi gì, chỉ nghe lời xin dừng.
struct Other(mpsc::UnboundedSender<()>);

impl Watcher for Other {
    fn record(&self, _: CallRecord) {}

    fn stop_asked(&self) {
        let _ = self.0.send(());
    }
}

impl Mask for Other {
    fn field(&self, _: &str, value: &str) -> String {
        value.to_owned()
    }

    fn url(&self, url: &str) -> String {
        url.to_owned()
    }

    fn body(&self, text: &str) -> String {
        text.to_owned()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mock_run_by_another_program_is_shown_and_can_be_stopped() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let files = Workspace::open(shop.bench.root()).unwrap();
    let plan = Plan::read(&files, &mock, &Scopes::default()).unwrap();
    let (stop, mut asked) = mpsc::unbounded_channel();
    let other = Arc::new(Other(stop));
    let options = Options {
        run: 0,
        lan: false,
        token: "ma-cua-chuong-trinh-khac".into(),
        datasets: None,
    };
    let live = Live::start(plan, PortChoice::Any, options, other.clone(), other)
        .await
        .unwrap();
    // Dòng lệnh ghi đường dẫn thật, còn app giữ đường dẫn người dùng đã chọn, có thể đi qua
    // một lối tắt. Hai cách viết đó vẫn là một workspace.
    let elsewhere = tempfile::tempdir().unwrap();
    let shortcut = elsewhere.path().join("loi-tat");
    std::os::unix::fs::symlink(files.root(), &shortcut).unwrap();
    let entry = running::Running {
        mock: mock.clone(),
        name: "Đơn hàng".into(),
        workspace: shortcut,
        port: live.port(),
        token: "ma-cua-chuong-trinh-khac".into(),
        pid: std::process::id() + 1,
        command: false,
        started: None,
    };
    let _listed = running::list_in(&shop.bench.data_dir(), &entry).unwrap();

    let state = shop.bench.call("mock.state", json!({})).await;
    assert_eq!(state[0]["mock"], mock, "{state}");
    assert_eq!(state[0]["run"], Value::Null);
    assert_eq!(state[0]["port"], live.port());

    shop.bench.call("mock.stop", json!({ "mock": mock })).await;
    let heard = tokio::time::timeout(Duration::from_secs(5), asked.recv()).await;
    assert!(heard.is_ok(), "the other program must be asked to stop");
    live.stop().await;
    assert!(
        TcpStream::connect(("127.0.0.1", live.port()))
            .await
            .is_err()
    );
    assert_eq!(shop.bench.call("mock.state", json!({})).await, json!([]));
}

/// Cửa sổ dòng lệnh bị giết thì không ai ghi là lần chạy đã dừng.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_line_run_that_died_is_not_shown_as_running() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let data = shop.bench.data_dir();
    let key = Arc::new(FileKey(data.join("key")));
    let db = Db::open_beside(&data.join(DATABASE), key).unwrap();
    let new = NewMockRun {
        kind: "mock".into(),
        owner: mock.clone(),
        name: "Đơn hàng".into(),
        source: "cli".into(),
        port: 1,
    };
    db.start_mock_run(&shop.bench.workspace, &new).unwrap();

    let found = runs(&shop.bench, &mock).await;
    assert_eq!(found[0]["state"], "interrupted", "{found:?}");
    let ids = json!({ "ids": [found[0]["id"]] });
    shop.bench.call("mock.removeRuns", ids).await;
    assert_eq!(runs(&shop.bench, &mock).await, Vec::<Value>::new());
}
