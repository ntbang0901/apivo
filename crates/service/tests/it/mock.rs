use std::time::Duration;

use s1post_service::AppEvent;
use s1post_testkit::Server;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use crate::support::{Bench, heard, leaks::assert_not_on_disk, request, runs};

const SECRET: &str = "chuoi-rat-kin-cua-mock";

/// Calls the mock like another program on the machine.
pub(crate) async fn http(
    port: u64,
    method: &str,
    path: &str,
    headers: &[&str],
    body: &str,
) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port as u16))
        .await
        .unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    for header in headers {
        head += header;
        head += "\r\n";
    }
    head += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
    stream.write_all(head.as_bytes()).await.unwrap();
    let mut answer = vec![];
    stream.read_to_end(&mut answer).await.unwrap();
    let text = String::from_utf8_lossy(&answer).into_owned();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, text)
}

fn example(name: &str, status: u16, body: &str) -> Value {
    json!({ "id": format!("vd-{name}"), "name": name,
        "response": { "status": status, "body": body } })
}

pub(crate) struct Shop {
    pub bench: Bench,
    pub collection: String,
    pub orders: String,
}

impl Shop {
    pub async fn new() -> Self {
        let bench = Bench::new().await;
        let shop = json!({ "kind": "collection", "name": "Đơn hàng",
            "variables": [
                { "name": "ten", "value": "Cửa hàng 🐸" },
                { "name": "token", "secret": true },
            ] });
        let collection = bench.add(None, shop).await;
        let set = json!({ "scope": collection, "name": "token", "value": SECRET, "secret": true });
        bench.call("variables.set", set).await;
        let mut doc = request("Xem đơn", "{{baseUrl}}/orders/:id");
        doc["examples"] = json!([example(
            "200 OK",
            200,
            r#"{"ten":"{{ten}}","ma":"{{id}}","khoa":"{{token}}"}"#
        )]);
        let orders = bench.add(Some(&collection), doc).await;
        Self {
            bench,
            collection,
            orders,
        }
    }

    pub async fn make(&self) -> String {
        let from = json!({ "from": { "type": "collection", "id": self.collection } });
        let made = self.bench.call("mock.make", from).await;
        made["mock"].as_str().unwrap().into()
    }
}

pub(crate) async fn start(bench: &Bench, mock: &str) -> (u64, i64) {
    let running = bench.call("mock.start", json!({ "mock": mock })).await;
    (
        running["port"].as_u64().unwrap(),
        running["run"].as_i64().unwrap(),
    )
}

/// The log line is written after answering, so wait for it.
pub(crate) async fn rows(bench: &Bench, run: i64, count: usize) -> Vec<Value> {
    for _ in 0..200 {
        let page = bench
            .call(
                "mock.calls",
                json!({ "run": run, "filter": {}, "limit": 100 }),
            )
            .await;
        let rows = page["rows"].as_array().unwrap().clone();
        if rows.len() >= count {
            return rows;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the log does not have {count} rows");
}

/// The mock rereads files right after a change, but not within the save call itself.
async fn until(port: u64, path: &str, wanted: &str) {
    for _ in 0..200 {
        if http(port, "GET", path, &[], "").await.1.contains(wanted) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the mock did not switch to {wanted}");
}

pub(crate) async fn save(bench: &Bench, id: &str, change: impl FnOnce(&mut Value)) {
    let view = bench.call("item.read", json!({ "id": id })).await;
    let mut doc = view["doc"].clone();
    change(&mut doc);
    let params = json!({ "id": id, "doc": doc, "expected": view["revision"] });
    bench.call("item.save", params).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_becomes_a_server_that_answers_with_its_examples() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, run) = start(&shop.bench, &mock).await;
    let (status, answer) = http(
        port,
        "GET",
        "/orders/7",
        &["Authorization: Bearer abc-123456789"],
        "",
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert!(
        answer.contains(r#"{"ten":"Cửa hàng 🐸","ma":"7","khoa":"{{token}}"}"#),
        "{answer}"
    );
    assert!(!answer.contains(SECRET));
    let (status, _) = http(port, "GET", "/khong-co", &[], "").await;
    assert_eq!(status, 404);

    let log = rows(&shop.bench, run, 2).await;
    assert_eq!(log[0]["status"], 404);
    assert_eq!(log[1]["example"]["name"], "200 OK");
    let one = shop
        .bench
        .call("mock.call", json!({ "run": run, "seq": log[1]["seq"] }))
        .await;
    let shown = one.to_string();
    assert!(
        !shown.contains(SECRET) && !shown.contains("abc-123456789"),
        "{shown}"
    );
    assert!(
        shop.bench
            .call("mock.endpoints", json!({ "mock": mock }))
            .await["warnings"]
            .to_string()
            .contains("token")
    );

    let state = shop.bench.call("mock.state", json!({})).await;
    assert_eq!(state[0]["counts"]["total"], 2);
    assert_eq!(state[0]["counts"]["unmatched"], 1);

    shop.bench.call("mock.stop", json!({ "mock": mock })).await;
    assert!(
        TcpStream::connect(("127.0.0.1", port as u16))
            .await
            .is_err()
    );
    assert_not_on_disk(shop.bench.dir(), SECRET);
    assert_not_on_disk(shop.bench.dir(), "abc-123456789");

    let bench = shop.bench.restart().await;
    let runs = bench.call("mock.runs", json!({ "mock": mock })).await;
    assert_eq!(runs[0]["state"], "stopped", "{runs}");
    assert_eq!(runs[0]["counts"]["total"], 2);
    assert_eq!(rows(&bench, run, 2).await.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_edits_reach_a_running_mock_on_the_same_port() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, _) = start(&shop.bench, &mock).await;
    save(&shop.bench, &shop.orders, |doc| {
        doc["examples"][0]["response"]["body"] = json!("đã sửa");
        doc["examples"]
            .as_array_mut()
            .unwrap()
            .push(example("404", 404, "không có đơn này"));
    })
    .await;
    until(port, "/orders/1", "đã sửa").await;

    save(&shop.bench, &mock, |doc| {
        let mut slow = json!({ "name": "het-hang" });
        slow["pins"] = json!({ shop.orders.clone(): "vd-404" });
        doc["scenarios"].as_array_mut().unwrap().push(slow);
    })
    .await;
    let running = shop
        .bench
        .call("mock.use", json!({ "mock": mock, "scenario": "het-hang" }))
        .await;
    assert_eq!(running["scenario"], "het-hang");
    until(port, "/orders/1", "không có đơn này").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_address_can_be_turned_into_an_example() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, run) = start(&shop.bench, &mock).await;
    let (status, _) = http(
        port,
        "POST",
        "/khach?moi=1",
        &["Content-Type: application/json"],
        r#"{"ten":"An"}"#,
    )
    .await;
    assert_eq!(status, 404);
    let seq = rows(&shop.bench, run, 1).await[0]["seq"].clone();
    let made = shop
        .bench
        .call("mock.exampleFrom", json!({ "run": run, "seq": seq }))
        .await;
    let view = shop
        .bench
        .call("item.read", json!({ "id": made["item"] }))
        .await;
    assert_eq!(view["doc"]["method"], "POST");
    assert_eq!(view["doc"]["url"], "{{baseUrl}}/khach");
    assert_eq!(view["doc"]["params"][0]["name"], "moi", "{view}");
    assert_eq!(view["doc"]["examples"][0]["id"], made["example"]);
    for _ in 0..200 {
        if http(port, "POST", "/khach?moi=1", &[], "").await.0 == 200 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the mock must use the new example");
}

/// Saving from the log must not turn a call into a broken example that looks complete.
#[tokio::test(flavor = "multi_thread")]
async fn an_example_saved_from_the_log_is_honest_about_what_it_kept() {
    let shop = Shop::new().await;
    let mut long = request("Tải về", "{{baseUrl}}/dai");
    long["examples"] = json!([{ "id": "vd-dai", "name": "dài", "response": {
        "status": 200, "body": "ă".repeat(200_000),
        "headers": [{ "name": "Set-Cookie", "value": "phien=abcdef123456" }] } }]);
    let mut picture = request("Ảnh", "{{baseUrl}}/anh");
    // The first four bytes of a PNG.
    picture["examples"] = json!([{ "id": "vd-anh", "name": "ảnh", "response": {
        "status": 200, "body": "iVBORw==", "base64": true } }]);
    shop.bench.add(Some(&shop.collection), long).await;
    shop.bench.add(Some(&shop.collection), picture).await;
    let mock = shop.make().await;
    let scenarios = json!([
        { "name": "default", "default": true },
        { "name": "dut", "faults": { "end": "close" } },
    ]);
    save(&shop.bench, &mock, |doc| doc["scenarios"] = scenarios).await;
    let (port, run) = start(&shop.bench, &mock).await;
    http(port, "GET", "/dai", &[], "").await;
    http(port, "GET", "/anh", &[], "").await;
    let mut closed = TcpStream::connect(("127.0.0.1", port as u16))
        .await
        .unwrap();
    let asked = "GET /orders/1 HTTP/1.1\r\nHost: localhost\r\nx-mock-scenario: dut\r\n\r\n";
    closed.write_all(asked.as_bytes()).await.unwrap();
    closed.read_to_end(&mut vec![]).await.unwrap();

    let mut saved = vec![];
    for row in rows(&shop.bench, run, 3).await.iter().rev() {
        let params = json!({ "run": run, "seq": row["seq"] });
        let made = shop.bench.call("mock.exampleFrom", params).await;
        let read = json!({ "id": made["item"] });
        let view = shop.bench.call("item.read", read).await;
        let examples = view["doc"]["examples"].as_array().unwrap();
        let found = examples.iter().find(|one| one["id"] == made["example"]);
        saved.push(found.unwrap()["response"].clone());
    }
    let [long, picture, closed] = &saved[..] else {
        panic!("{saved:?}");
    };
    assert_eq!(long["cut"], true, "only the start of a long body is kept");
    assert!(
        !long["headers"].to_string().contains('•'),
        "{}",
        long["headers"]
    );
    assert_eq!(picture["base64"], true);
    assert_eq!(picture["body"], "iVBORw==");
    // Nothing was returned, so the new example is an empty one to edit.
    assert_eq!(closed["status"], 200);
    assert_eq!(closed["body"], "{}");
}

#[tokio::test(flavor = "multi_thread")]
async fn mocks_can_be_built_without_a_collection() {
    let bench = Bench::new().await;
    let spec = "openapi: 3.0.0\ninfo: {title: Thú cưng, version: '1'}\npaths:\n  /pets:\n    get:\n      responses:\n        '200':\n          description: ok\n          content:\n            application/json:\n              example: [{name: Mực}]\n";
    let sources = [
        (
            json!({ "type": "json", "method": "get", "path": "xin-chao", "status": 201, "body": "{\"loi\":\"chào\"}" }),
            "/xin-chao",
            "chào",
        ),
        (
            json!({ "type": "template", "template": "products" }),
            "/products",
            "price",
        ),
        (
            json!({ "type": "spec", "source": { "type": "text", "text": spec } }),
            "/pets",
            "Mực",
        ),
    ];
    let mut ports = vec![];
    for (from, path, wanted) in sources {
        let made = bench.call("mock.make", json!({ "from": from })).await;
        let mock = made["mock"].as_str().unwrap();
        let view = bench.call("item.read", json!({ "id": mock })).await;
        ports.push(view["doc"]["port"].as_u64().unwrap_or(4500));
        let (port, _) = start(&bench, mock).await;
        let (_, answer) = http(port, "GET", path, &[], "").await;
        assert!(answer.contains(wanted), "{path}: {answer}");
    }
    assert_eq!(ports, [4500, 4501, 4502]);

    let bad = json!({ "from": { "type": "json", "method": "GET", "path": "/a", "status": 200, "body": "{\"a\":" } });
    assert!(
        bench
            .fails("mock.make", bad)
            .await
            .message
            .contains("line 1")
    );
    let nothing = json!({ "from": { "type": "spec", "source": { "type": "text", "text": "chẳng phải tài liệu" } } });
    assert!(!bench.fails("mock.make", nothing).await.message.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn history_sends_become_examples_without_their_secrets() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, _) = start(&shop.bench, &mock).await;
    for number in ["1", "2"] {
        let doc = json!({ "method": "GET", "url": format!("http://localhost:{port}/orders/{number}"),
            "headers": [{ "name": "Authorization", "value": format!("Bearer {SECRET}") }] });
        shop.bench.send(json!({ "doc": doc })).await;
    }
    let history = shop
        .bench
        .call("history.list", json!({ "filter": {} }))
        .await;
    let ids: Vec<Value> = history["entries"]
        .as_array()
        .unwrap_or_else(|| history.as_array().unwrap())
        .iter()
        .map(|entry| entry["id"].clone())
        .collect();
    let made = shop
        .bench
        .call(
            "mock.make",
            json!({ "from": { "type": "sends", "ids": ids } }),
        )
        .await;
    let tree = shop.bench.call("workspace.tree", json!({})).await;
    let collection = made["collection"].as_str().unwrap();
    assert_eq!(
        tree["nodes"][collection]["children"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "{tree}"
    );
    assert!(!shop.bench.files().contains(SECRET));
}

#[tokio::test(flavor = "multi_thread")]
async fn pointing_an_environment_leaves_the_real_one_alone() {
    let shop = Shop::new().await;
    let real = json!({ "kind": "environment", "name": "Thật",
        "variables": [{ "name": "baseUrl", "value": "https://api.that.vn" }] });
    let real = shop.bench.add(None, real).await;
    let mock = shop.make().await;
    let bases = shop
        .bench
        .call("run.bases", json!({ "targets": [shop.collection] }))
        .await;
    assert_eq!(bases[0]["name"], "{{baseUrl}}", "{bases}");
    let found = shop
        .bench
        .call("mock.addresses", json!({ "mock": mock }))
        .await;
    assert_eq!(found[0]["name"], "baseUrl", "{found}");
    let pointed = shop
        .bench
        .call(
            "mock.point",
            json!({ "mock": mock, "variable": "baseUrl", "base": real }),
        )
        .await;
    assert_eq!(pointed["name"], "Đơn hàng (mock)");
    let view = shop
        .bench
        .call("item.read", json!({ "id": pointed["environment"] }))
        .await;
    assert!(
        view["doc"]["variables"][0]["value"]
            .as_str()
            .unwrap()
            .starts_with("http://localhost:")
    );
    let old = shop.bench.call("item.read", json!({ "id": real })).await;
    assert_eq!(old["doc"]["variables"][0]["value"], "https://api.that.vn");
}

/// The `baseUrl` requests will use with this environment selected.
async fn base_url(bench: &Bench, environment: &Value) -> String {
    let params = json!({ "environment": environment });
    let visible = bench.call("variables.visible", params).await;
    let found = visible.as_array().unwrap().iter();
    let found = found.filter(|one| one["name"] == "baseUrl" && one["shadowed"] != true);
    let mut values = found.filter_map(|one| one["value"].as_str());
    values.next().unwrap().to_owned()
}

fn localhost(port: u64) -> String {
    format!("http://localhost:{port}")
}

/// The port in the mock file is held by another program.
async fn taken_port(bench: &Bench, mock: &str) -> (std::net::TcpListener, u16) {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    save(bench, mock, |doc| doc["port"] = json!(port)).await;
    (taken, port)
}

async fn settles_to(bench: &Bench, environment: &Value, wanted: &str) {
    for _ in 0..200 {
        if base_url(bench, environment).await == wanted {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let found = base_url(bench, environment).await;
    panic!("the environment still points at {found}, not {wanted}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_mock_environment_follows_the_port_the_mock_really_uses() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let pointed = shop
        .bench
        .call("mock.point", json!({ "mock": mock, "variable": "baseUrl" }))
        .await;
    let environment = pointed["environment"].clone();

    // Change the port after creating the environment: running the mock must point it at the new
    // port.
    let free = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };
    save(&shop.bench, &mock, |doc| doc["port"] = json!(free)).await;
    let (port, _) = start(&shop.bench, &mock).await;
    settles_to(&shop.bench, &environment, &localhost(port)).await;

    // Recreating reuses the old environment, and the file address follows the new port.
    shop.bench.call("mock.stop", json!({ "mock": mock })).await;
    let again = shop
        .bench
        .call("mock.point", json!({ "mock": mock, "variable": "baseUrl" }))
        .await;
    assert_eq!(again["environment"], environment);
    let view = shop
        .bench
        .call("item.read", json!({ "id": environment }))
        .await;
    assert_eq!(view["doc"]["variables"][0]["value"], localhost(port));
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_a_running_mock_takes_back_the_fallback_port() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (_taken, wanted) = taken_port(&shop.bench, &mock).await;
    let pointed = shop
        .bench
        .call("mock.point", json!({ "mock": mock, "variable": "baseUrl" }))
        .await;
    let environment = pointed["environment"].clone();
    let (port, _) = start(&shop.bench, &mock).await;
    assert_eq!(base_url(&shop.bench, &environment).await, localhost(port));

    shop.bench
        .call("item.remove", json!({ "ids": [mock] }))
        .await;
    settles_to(&shop.bench, &environment, &localhost(wanted.into())).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_workspace_takes_back_the_fallback_port() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (_taken, wanted) = taken_port(&shop.bench, &mock).await;
    let pointed = shop
        .bench
        .call("mock.point", json!({ "mock": mock, "variable": "baseUrl" }))
        .await;
    let environment = pointed["environment"].clone();
    start(&shop.bench, &mock).await;

    let root = shop.bench.root();
    shop.bench.call("workspace.close", json!({})).await;
    let params = json!({ "path": root });
    shop.bench
        .app
        .call(None, "workspace.open", params)
        .await
        .unwrap();
    settles_to(&shop.bench, &environment, &localhost(wanted.into())).await;
}

/// Quitting stops mocks before anyone removes fallback port addresses.
#[tokio::test(flavor = "multi_thread")]
async fn quitting_with_a_mock_running_does_not_leave_the_fallback_port_behind() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (_taken, wanted) = taken_port(&shop.bench, &mock).await;
    let pointed = shop
        .bench
        .call("mock.point", json!({ "mock": mock, "variable": "baseUrl" }))
        .await;
    let environment = pointed["environment"].clone();
    let (port, _) = start(&shop.bench, &mock).await;
    assert_eq!(base_url(&shop.bench, &environment).await, localhost(port));

    let bench = shop.bench.restart().await;
    assert_eq!(
        base_url(&bench, &environment).await,
        localhost(wanted.into())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_duplicated_mock_has_its_own_port_and_no_environment() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    shop.bench
        .call("mock.point", json!({ "mock": mock, "variable": "baseUrl" }))
        .await;
    let copy = shop
        .bench
        .call("item.duplicate", json!({ "id": mock }))
        .await;
    let read = |id: Value| shop.bench.call("item.read", json!({ "id": id }));
    let original = read(json!(mock)).await;
    let copied = read(copy["id"].clone()).await;
    assert_ne!(copied["doc"]["port"], original["doc"]["port"]);
    assert!(original["doc"]["address"].is_object(), "{original}");
    assert!(copied["doc"]["address"].is_null(), "{copied}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_port_is_reported_and_closing_the_workspace_stops_the_mock() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let wanted = taken.local_addr().unwrap().port();
    save(&shop.bench, &mock, |doc| doc["port"] = json!(wanted)).await;
    let mut events = shop.bench.app.events();
    let running = shop.bench.call("mock.start", json!({ "mock": mock })).await;
    assert_eq!(running["busy"]["port"], wanted);
    let port = running["port"].as_u64().unwrap();
    assert_ne!(port, u64::from(wanted));
    let runs = shop.bench.call("mock.runs", json!({ "mock": mock })).await;
    assert_eq!(runs[0]["port"], port);
    heard(&mut events, |event| matches!(event, AppEvent::MocksChanged)).await;
    http(port, "GET", "/orders/1", &[], "").await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::MockCalls { .. })
    })
    .await;

    shop.bench.call("workspace.close", json!({})).await;
    for _ in 0..200 {
        if TcpStream::connect(("127.0.0.1", port as u16))
            .await
            .is_err()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("closing the workspace must stop the mock");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_runs_against_its_mock_without_touching_the_real_server() {
    let shop = Shop::new().await;
    let server = Server::start();
    let env = json!({ "kind": "environment", "name": "Thật",
        "variables": [{ "name": "baseUrl", "value": server.url("/v1") }] });
    let env = shop.bench.add(None, env).await;
    let mock = shop.make().await;
    let config = json!({ "mocks": [{ "url": "{{baseUrl}}", "mock": mock }] });
    let params = json!({ "targets": [shop.collection], "config": config, "environment": env });
    let shown = shop.bench.call("run.command", params.clone()).await;
    let command = shown["command"].as_str().unwrap();
    assert!(
        command.contains("--use-mock '{{baseUrl}} Đơn hàng'"),
        "{command}"
    );

    // With two same-named mocks the command line cannot tell which, so call by ID.
    let twin = shop
        .bench
        .call("item.duplicate", json!({ "id": mock }))
        .await["id"]
        .clone();
    save(&shop.bench, twin.as_str().unwrap(), |doc| {
        doc["name"] = json!("Đơn hàng")
    })
    .await;
    let shown = shop.bench.call("run.command", params.clone()).await;
    let command = shown["command"].as_str().unwrap();
    assert!(
        command.contains(&format!("--use-mock '{{{{baseUrl}}}} {mock}'")),
        "{command}"
    );

    let opened = runs::run(&shop.bench, params).await;
    assert!(server.requests().is_empty());
    let report = runs::item(&shop.bench, &opened, 0).await["report"].clone();
    assert_eq!(report["response"]["status"], 200, "{report}");
    assert_eq!(report["hops"][0]["connection"]["mock"], "Đơn hàng");
    let logged = shop.bench.call("mock.runs", json!({ "mock": mock })).await;
    assert_eq!(logged[0]["source"], "run");
    assert_eq!(logged[0]["counts"]["total"], 1, "{logged}");
    assert_eq!(logged[0]["state"], "stopped");
    // A run's own mock does not show as the one the user has open.
    assert_eq!(shop.bench.call("mock.state", json!({})).await, json!([]));

    let gone = json!({ "mocks": [{ "url": "{{baseUrl}}", "mock": mock, "scenario": "khong-co" }] });
    let params = json!({ "targets": [shop.collection], "config": gone, "environment": env });
    let error = shop.bench.fails("run.start", params).await;
    assert!(error.message.contains("khong-co"), "{}", error.message);
}

/// A burst of changes (scripts setting variables, a Git pull) needs one reread. Rereading per event
/// would answer with old data for seconds.
#[tokio::test(flavor = "multi_thread")]
async fn a_burst_of_changes_does_not_leave_the_mock_behind() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, _) = start(&shop.bench, &mock).await;
    for number in 0..150 {
        let set = json!({ "scope": shop.collection, "name": "ten", "value": format!("ban-{number}"), "secret": false });
        shop.bench.call("variables.set", set).await;
    }
    let started = std::time::Instant::now();
    until(port, "/orders/1", "ban-149").await;
    let late = started.elapsed();
    assert!(late < Duration::from_secs(3), "{late:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_log_is_searched_by_the_path_as_people_write_it() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, run) = start(&shop.bench, &mock).await;
    http(port, "GET", "/%C4%91%C6%A1n%20h%C3%A0ng?q=1", &[], "").await;
    http(port, "GET", "/orders/1", &[], "").await;
    rows(&shop.bench, run, 2).await;
    for (typed, wanted) in [
        ("ĐƠN HÀNG", 1),
        ("%c4%91", 1),
        ("Orders", 1),
        ("/", 2),
        ("khác", 0),
    ] {
        let params = json!({ "run": run, "filter": { "path": typed } });
        let page = shop.bench.call("mock.calls", params).await;
        assert_eq!(
            page["rows"].as_array().unwrap().len(),
            wanted,
            "{typed}: {page}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn calls_left_without_an_answer_can_be_filtered() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    save(&shop.bench, &mock, |doc| {
        doc["scenarios"][0]["faults"] = json!({ "end": "close", "only": ["GET /orders/1"] });
    })
    .await;
    let (port, run) = start(&shop.bench, &mock).await;
    http(port, "GET", "/khac", &[], "").await;
    let mut line = TcpStream::connect(("127.0.0.1", port as u16))
        .await
        .unwrap();
    line.write_all(b"GET /orders/1 HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .await
        .unwrap();
    let _ = line.read_to_end(&mut vec![]).await;
    rows(&shop.bench, run, 2).await;
    for (status, wanted) in [(0, "/orders/1"), (4, "/khac")] {
        let params = json!({ "run": run, "filter": { "status": status } });
        let page = shop.bench.call("mock.calls", params).await;
        assert_eq!(page["rows"].as_array().unwrap().len(), 1, "{page}");
        assert_eq!(page["rows"][0]["path"], wanted);
    }
}

/// A masked value in a path copied into an example would never match the next call.
#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_parameter_becomes_a_blank_to_fill_in() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, run) = start(&shop.bench, &mock).await;
    http(
        port,
        "GET",
        "/khach?api_key=khoa-that-1234&trang=2",
        &[],
        "",
    )
    .await;
    let seq = rows(&shop.bench, run, 1).await[0]["seq"].clone();
    let asked = json!({ "run": run, "seq": seq });
    let made = shop.bench.call("mock.exampleFrom", asked).await;
    let view = shop
        .bench
        .call("item.read", json!({ "id": made["item"] }))
        .await;
    let params = &view["doc"]["examples"][0]["request"]["params"];
    assert_eq!(params[0]["value"], "{{api_key}}", "{view}");
    assert_eq!(params[1]["value"], "2");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_pasted_whole_keeps_only_its_path() {
    let bench = Bench::new().await;
    let from = json!({ "from": { "type": "json", "method": "GET", "status": 200, "body": "1",
        "path": "https://api.vn/v1/khach?moi=1" } });
    let made = bench.call("mock.make", from).await;
    let mock = made["mock"].as_str().unwrap();
    let found = bench.call("mock.endpoints", json!({ "mock": mock })).await;
    assert_eq!(found["endpoints"][0]["path"], "/v1/khach", "{found}");
    let (port, _) = start(&bench, mock).await;
    assert_eq!(http(port, "GET", "/v1/khach?moi=1", &[], "").await.0, 200);
}

/// Testers need to know whether the app sends the right token. The real value only lives in the
/// running mock's memory and is shown only when asked.
#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_value_can_be_seen_while_the_mock_runs() {
    let shop = Shop::new().await;
    let mock = shop.make().await;
    let (port, run) = start(&shop.bench, &mock).await;
    let login = format!("Authorization: Bearer {SECRET}");
    http(
        port,
        "POST",
        "/dang-nhap?token=ma-tren-duong-dan-5",
        &[&login],
        r#"{"password":"mat-khau-that-9"}"#,
    )
    .await;
    http(port, "GET", "/orders/1", &["Accept: */*"], "").await;
    let log = rows(&shop.bench, run, 2).await;
    let ask = |row: &Value, open: bool| json!({ "run": run, "seq": row["seq"], "open": open });
    let plain = shop.bench.call("mock.call", ask(&log[0], false)).await;
    assert_eq!(plain["hides"], false, "{plain}");

    let closed = shop.bench.call("mock.call", ask(&log[1], false)).await;
    assert_eq!(closed["hides"], true);
    let text = closed.to_string();
    assert!(
        !text.contains(SECRET)
            && !text.contains("mat-khau-that-9")
            && !text.contains("ma-tren-duong-dan-5"),
        "{text}"
    );
    let open = shop.bench.call("mock.call", ask(&log[1], true)).await;
    assert_eq!(open["call"]["path"], "/dang-nhap?token=ma-tren-duong-dan-5");
    let request = open["call"]["detail"]["request"].to_string();
    assert!(
        request.contains(SECRET) && request.contains("mat-khau-that-9"),
        "{request}"
    );
    // A request opened from here is saved locally, so it still carries no secret.
    assert!(!open["request"].to_string().contains(SECRET));

    shop.bench.call("mock.stop", json!({ "mock": mock })).await;
    let later = shop.bench.call("mock.call", ask(&log[1], true)).await;
    assert_eq!(
        later["hides"], false,
        "there is nowhere left to view it, so do not offer"
    );
    assert!(!later.to_string().contains(SECRET));
    assert_not_on_disk(shop.bench.dir(), SECRET);
    assert_not_on_disk(shop.bench.dir(), "mat-khau-that-9");
}
