//! Kho bí mật ngoài nhìn từ phía giao diện, với Vault giả.

use std::{fs, time::Duration};

use s1post_service::{AppEvent, ErrorCode};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{
    Bench, heard,
    leaks::{assert_not_on_disk, assert_nowhere},
    request,
};

const VALUE: &str = "gia-tri+rat/kin 7c1e";
/// Trường khác của cùng secret: app không biết để che, nên không được ghi nó ở đâu.
const OTHER: &str = "truong-khac-b81f";

fn kv2(value: &str) -> Reply {
    Reply::json(&json!({ "data": { "data": { "password": value, "note": OTHER } } }))
}

/// Vault giả có một secret KV 2 ở `secret/app/prod`, mỗi lượt đọc trả giá trị kế tiếp.
fn vault_server(values: &[&str]) -> Server {
    let server = Server::start();
    server.reply(
        "/v1/sys/internal/ui/mounts/secret/app/prod",
        Reply::json(&json!({ "data": {
            "path": "secret/", "type": "kv", "options": { "version": "2" },
        } })),
    );
    for value in values {
        server.reply("/v1/secret/data/app/prod", kv2(value));
    }
    server
}

async fn connect(bench: &Bench, address: &str, auth: Value) -> String {
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": address, "auth": auth },
        "credentials": { "token": "hvs-token-thu" },
    });
    let added = bench.call("keystore.add", params).await;
    added["id"].as_str().unwrap().into()
}

async fn link(bench: &Bench, store: &str, name: &str, extra: Value) -> String {
    let mut params = json!({ "name": name, "store": store, "place": "secret/app/prod#password" });
    let fields = extra.as_object().unwrap().clone();
    params.as_object_mut().unwrap().extend(fields);
    let added = bench.call("vault.link", params).await;
    added["id"].as_str().unwrap().into()
}

async fn linked_vault(bench: &Bench, server: &Server) -> String {
    let store = connect(bench, &server.url(""), json!({ "method": "token" })).await;
    link(bench, &store, "Khóa prod", json!({})).await;
    store
}

fn draft(url: impl Into<String>) -> Value {
    json!({ "doc": {
        "name": "Nháp", "method": "GET", "url": url.into(),
        "headers": [{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }],
    } })
}

fn reads(server: &Server) -> usize {
    let requests = server.requests();
    let data = requests
        .iter()
        .filter(|one| one.target().starts_with("/v1/secret/data/"));
    data.count()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_item_sends_the_value_of_the_store_and_keeps_it_nowhere() {
    let store_server = vault_server(&[VALUE, "gia-tri-moi-55aa"]);
    let server = Server::start();
    server.reply("/lap-lai", Reply::text(format!("nhận {VALUE}")));
    let bench = Bench::new().await;
    let store = linked_vault(&bench, &store_server).await;

    let items = bench.call("vault.list", json!({})).await;
    assert_eq!(items[0]["storeName"], "Vault công ty");
    assert_eq!(items[0]["place"], "kv2:secret:app/prod#password");
    assert_eq!(items[0]["hasValue"], true);

    let preview = bench
        .call("request.preview", draft(server.url("/lap-lai")))
        .await;
    assert_nowhere(preview.to_string().as_bytes(), VALUE, "xem trước");
    assert_eq!(reads(&store_server), 0, "xem trước không được gọi kho");

    let report = bench.send(draft(server.url("/lap-lai"))).await;
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(server.requests()[0].header("x-khoa"), Some(VALUE));
    let console = bench.call("console.list", json!({})).await;
    let kinds: Vec<&str> = console
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|line| line["body"]["type"].as_str())
        .collect();
    assert!(kinds.contains(&"keystore"), "{kinds:?}");
    assert!(
        console.to_string().contains("GET secret/data/app/prod"),
        "{console}"
    );
    let history = bench
        .call("history.open", json!({ "id": report["history"] }))
        .await;
    for (shown, place) in [
        (&report, "kết quả"),
        (&console, "console"),
        (&history, "lịch sử"),
    ] {
        for secret in [VALUE, OTHER, "hvs-token-thu"] {
            assert_nowhere(shown.to_string().as_bytes(), secret, place);
        }
    }
    for secret in [VALUE, OTHER, "hvs-token-thu"] {
        assert_not_on_disk(bench.dir(), secret);
    }

    bench.send(draft(server.url("/a"))).await;
    assert_eq!(reads(&store_server), 1, "trong tuổi giữ thì không lấy lại");
    bench.call("keystore.forget", json!({ "id": store })).await;
    bench.send(draft(server.url("/a"))).await;
    assert_eq!(
        server.requests()[2].header("x-khoa"),
        Some("gia-tri-moi-55aa")
    );

    let id = &bench.call("vault.list", json!({})).await[0]["id"];
    let shown = bench.call("vault.reveal", json!({ "id": id })).await;
    assert_eq!(shown, "gia-tri-moi-55aa");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_request_drops_an_old_value_and_says_so() {
    let store_server = vault_server(&["mat-khau-cu-1111", "mat-khau-moi-2222"]);
    let server = Server::start();
    server.reply("/dang-nhap", Reply::new(200));
    server.reply("/dang-nhap", Reply::new(401));
    server.reply("/dang-nhap", Reply::new(200));
    let bench = Bench::new().await;
    bench.app.use_stale_after(Duration::ZERO);
    linked_vault(&bench, &store_server).await;

    let first = bench.send(draft(server.url("/dang-nhap"))).await;
    assert_eq!(first["stale"], json!([]));
    let refused = bench.send(draft(server.url("/dang-nhap"))).await;
    assert_eq!(refused["stale"][0]["name"], "Khóa prod", "{refused}");
    assert_eq!(server.requests().len(), 2, "không tự gửi lại");
    bench.send(draft(server.url("/dang-nhap"))).await;
    assert_eq!(
        server.requests()[2].header("x-khoa"),
        Some("mat-khau-moi-2222")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_fetches_again_after_the_server_refuses_an_old_value() {
    let store_server = vault_server(&["mat-khau-cu-3333", "mat-khau-moi-4444"]);
    let server = Server::start();
    server.reply("/a", Reply::new(401));
    let bench = Bench::new().await;
    bench.app.use_stale_after(Duration::ZERO);
    linked_vault(&bench, &store_server).await;
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Hai" }))
        .await;
    for at in 0..2 {
        let mut doc = request(&format!("Số {at}"), server.url("/a"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        bench.add(Some(&collection), doc).await;
    }
    let mut events = bench.app.events();
    let params = json!({ "targets": [collection], "config": {} });
    bench.call("run.start", params).await;
    heard(&mut events, |event| {
        matches!(event, AppEvent::RunEnded { .. })
    })
    .await;
    let sent: Vec<_> = server
        .requests()
        .iter()
        .map(|one| one.header("x-khoa").unwrap().to_owned())
        .collect();
    assert_eq!(sent, ["mat-khau-cu-3333", "mat-khau-moi-4444"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_that_cannot_answer_stops_the_request_and_a_run_waits_only_once() {
    let store_server = Server::start();
    store_server.reply(
        "/v1/secret/data/app/prod",
        Reply::new(503)
            .body(r#"{"errors":["Vault is sealed"]}"#)
            .delay(Duration::from_millis(100)),
    );
    let server = Server::start();
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;

    let report = bench.send(draft(server.url("/a"))).await;
    assert_eq!(report["state"], "notSent", "{report}");
    assert_eq!(report["error"]["kind"], "keystore");
    assert_eq!(
        report["error"]["keystore"],
        json!({ "store": "Vault công ty", "item": "Khóa prod" })
    );
    let message = report["error"]["message"].as_str().unwrap();
    assert!(message.contains("niêm phong"), "{message}");

    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Nhiều" }))
        .await;
    for at in 0..50 {
        let mut doc = request(&format!("Số {at}"), server.url("/a"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        bench.add(Some(&collection), doc).await;
    }
    let before = reads(&store_server);
    let summary = run(&bench, &collection).await;
    assert_eq!(reads(&store_server) - before, 1, "{summary}");
    assert!(server.requests().is_empty());

    // Lần sau thử lại từ đầu.
    bench.send(draft(server.url("/a"))).await;
    assert_eq!(reads(&store_server) - before, 2);
}

async fn run(bench: &Bench, collection: &str) -> Value {
    let mut events = bench.app.events();
    let params = json!({ "targets": [collection], "config": { "threads": 4 } });
    bench.call("run.start", params).await;
    let ended = heard(&mut events, |event| {
        matches!(event, AppEvent::RunEnded { .. })
    })
    .await;
    serde_json::to_value(ended).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_reads_a_shared_secret_once() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    linked_vault(&bench, &store_server).await;
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Nhiều" }))
        .await;
    for at in 0..50 {
        let mut doc = request(&format!("Số {at}"), server.url("/a"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        bench.add(Some(&collection), doc).await;
    }
    let summary = run(&bench, &collection).await;
    assert_eq!(server.requests().len(), 50, "{summary}");
    assert!(
        server
            .requests()
            .iter()
            .all(|one| one.header("x-khoa") == Some(VALUE))
    );
    assert_eq!(reads(&store_server), 1);
    assert_not_on_disk(bench.dir(), VALUE);
}

#[tokio::test(flavor = "multi_thread")]
async fn sending_asks_to_sign_in_and_goes_on_by_itself() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/auth/userpass/login/an",
        Reply::json(&json!({ "auth": { "client_token": "phien-9", "lease_duration": 3600 } })),
    );
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = json!({ "method": "password", "engine": "userpass", "username": "an" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;

    let mut events = bench.app.events();
    let sending = tokio::spawn({
        let app = bench.app.clone();
        let workspace = bench.workspace.clone();
        let params = json!({ "send": "gui", "request": draft(server.url("/a")) });
        async move { app.call(Some(&workspace), "request.send", params).await }
    });
    let asked = heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
    let asked = serde_json::to_value(asked).unwrap();
    assert_eq!(asked["ask"]["about"]["type"], "signIn", "{asked}");
    assert_eq!(asked["ask"]["about"]["step"], "password");
    assert_eq!(asked["ask"]["about"]["storeName"], "Vault công ty");

    let step = bench.call("keystore.signIn", json!({ "id": store })).await;
    assert_eq!(step["step"], "password");
    let answer = json!({ "id": store, "value": "mat-khau-nguoi-go" });
    bench.call("keystore.answer", answer).await;
    let report = sending.await.unwrap().unwrap();
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(server.requests()[0].header("x-khoa"), Some(VALUE));
    assert_not_on_disk(bench.dir(), "mat-khau-nguoi-go");
    assert_not_on_disk(bench.dir(), "phien-9");

    // Mở lại app thì phiên còn đó.
    let bench = bench.restart().await;
    bench.send(draft(server.url("/b"))).await;
    assert_eq!(server.requests()[1].header("x-khoa"), Some(VALUE));
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed[0]["state"]["type"], "ready", "{listed}");
    assert_eq!(listed[0]["signedIn"], true);
    bench.call("keystore.signOut", json!({ "id": store })).await;
    let report = bench.send(draft(server.url("/c"))).await;
    assert_eq!(report["error"]["kind"], "keystoreSignIn", "{report}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_vault_reaches_no_store_and_scripts_cannot_write_links() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    linked_vault(&bench, &store_server).await;
    let password = json!({ "password": "mat-khau-ket" });
    bench.call("vault.setPassword", password).await;
    bench.call("vault.lock", json!({})).await;
    let before = store_server.requests().len();
    let report = bench.send(draft(server.url("/a"))).await;
    assert_eq!(report["error"]["kind"], "vaultLocked", "{report}");
    assert_eq!(store_server.requests().len(), before);
    let error = bench.fails("keystore.check", json!({ "id": "x" })).await;
    assert_eq!(error.code, ErrorCode::VaultLocked);

    let unlock = json!({ "words": "mat-khau-ket", "recovery": false });
    bench.call("vault.unlock", unlock).await;
    let script = "await pm.vault.set('Khóa prod', 'ghi đè');";
    let mut events = bench.app.events();
    let sending = tokio::spawn({
        let app = bench.app.clone();
        let workspace = bench.workspace.clone();
        let mut request = draft(server.url("/b"));
        request["doc"]["scripts"] = json!({ "afterResponse": script });
        let params = json!({ "send": "gui", "request": request });
        async move { app.call(Some(&workspace), "request.send", params).await }
    });
    let asked = heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
    let asked = serde_json::to_value(asked).unwrap();
    let answer = json!({ "id": asked["ask"]["id"], "answer": "once" });
    bench.call("asks.answer", answer).await;
    let report = sending.await.unwrap().unwrap();
    assert!(
        report["scriptErrors"]
            .to_string()
            .contains("lấy từ kho ngoài"),
        "{report}"
    );
    let items = bench.call("vault.list", json!({})).await;
    assert_eq!(items[0]["place"], "kv2:secret:app/prod#password");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_item_goes_only_to_its_hosts() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;
    link(
        &bench,
        &store,
        "Khóa prod",
        json!({ "domains": ["api.vi-du.vn"] }),
    )
    .await;
    let report = bench.send(draft(server.url("/a"))).await;
    assert_eq!(report["error"]["kind"], "vaultHost", "{report}");
    assert!(server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_store_can_come_back_and_a_moved_one_asks_for_keys_again() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    let store = linked_vault(&bench, &store_server).await;

    bench.call("keystore.remove", json!({ "id": store })).await;
    let report = bench.send(draft(server.url("/a"))).await;
    let message = report["error"]["message"].as_str().unwrap();
    assert!(message.contains("đã bị xóa"), "{message}");
    assert_eq!(
        bench.call("vault.list", json!({})).await[0]["storeName"],
        Value::Null
    );
    bench.call("keystore.restore", json!({ "id": store })).await;
    let report = bench.send(draft(server.url("/b"))).await;
    assert_eq!(report["state"], "answered", "{report}");

    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed[0]["filled"], json!(["token"]));
    assert_eq!(listed[0]["items"], 1);
    assert_nowhere(
        listed.to_string().as_bytes(),
        "hvs-token-thu",
        "danh sách kho",
    );
    let mut config = listed[0]["config"].clone();
    config["address"] = json!("https://noi-khac.vi-du.vn");
    let changed = bench
        .call("keystore.change", json!({ "id": store, "config": config }))
        .await;
    assert_eq!(changed["cleared"], true);
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(
        listed[0]["filled"],
        json!([]),
        "không gửi khóa cũ sang máy khác"
    );

    let out = bench.dir().join("ket.json");
    let params = json!({ "path": out, "plain": true });
    let exported = bench.call("vault.export", params).await;
    assert_eq!(exported, json!({ "count": 0, "linked": 1 }));
    assert!(!fs::read_to_string(out).unwrap().contains("Khóa prod"));
}

#[tokio::test(flavor = "multi_thread")]
async fn places_are_tried_browsed_and_linked_in_bulk() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/secret/metadata/app?list=true",
        Reply::json(&json!({ "data": { "keys": ["prod", "cũ/"] } })),
    );
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;

    let tried = json!({ "store": store, "place": "secret/app/prod#password" });
    let tried = bench.call("vault.tryPlace", tried).await;
    assert_eq!(tried["length"], VALUE.chars().count());
    assert_eq!(tried["place"], "kv2:secret:app/prod#password");
    assert_eq!(tried["fields"], json!(["password", "note"]));
    let whole = json!({ "store": store, "place": "kv2:secret:app/prod" });
    let whole = bench.call("vault.tryPlace", whole).await;
    assert_eq!(whole["length"], Value::Null, "{whole}");

    let fields = json!({ "id": store, "at": "kv2:secret:app/prod" });
    let fields = bench.call("keystore.browse", fields).await;
    let many = json!({
        "store": store,
        "items": [
            { "name": "prod.password", "place": fields["entries"][0]["place"] },
            { "name": "prod.note", "place": fields["entries"][1]["place"] },
        ],
        "domains": ["api.vi-du.vn"],
    });
    bench.call("vault.linkMany", many.clone()).await;
    let again = bench.fails("vault.linkMany", many).await;
    assert_eq!(again.code, ErrorCode::Refused);
    let listed = json!({ "id": store, "at": "kv2:secret:app/prod" });
    let listed = bench.call("keystore.browse", listed).await;
    assert_eq!(listed["entries"][0]["linked"], "prod.password");
    let reach = bench.call("keystore.check", json!({ "id": store })).await;
    assert_eq!(reach["signedIn"], true, "{reach}");
}

/// Đóng vai trình duyệt được đưa về địa chỉ callback.
fn visit(address: &str) -> String {
    use std::io::{Read, Write};

    let (host, target) = address
        .strip_prefix("http://")
        .and_then(|rest| rest.split_once('/'))
        .unwrap();
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    write!(stream, "GET /{target} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut page = String::new();
    stream.read_to_string(&mut page).unwrap();
    page
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_on_the_browser_lets_the_waiting_request_go() {
    let store_server = vault_server(&[VALUE]);
    store_server.reply(
        "/v1/auth/oidc/oidc/auth_url",
        Reply::json(&json!({ "data": {
            "auth_url": "https://idp.example.com/dang-nhap?state=st-7&nonce=no-7",
        } })),
    );
    store_server.reply(
        "/v1/auth/oidc/oidc/callback",
        Reply::json(&json!({ "auth": { "client_token": "phien-oidc", "lease_duration": 3600 } })),
    );
    let server = Server::start();
    let bench = Bench::new().await;
    // Không ghi cổng thì app tự chọn, để các bộ test chạy cùng lúc không giành cổng 8250.
    let auth = json!({ "method": "oidc", "redirect": "http://127.0.0.1/oidc/callback" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;

    let mut events = bench.app.events();
    let sending = tokio::spawn({
        let app = bench.app.clone();
        let workspace = bench.workspace.clone();
        let params = json!({ "send": "gui", "request": draft(server.url("/a")) });
        async move { app.call(Some(&workspace), "request.send", params).await }
    });
    let asked = heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
    let asked = serde_json::to_value(asked).unwrap();
    assert_eq!(asked["ask"]["about"]["step"], "browser", "{asked}");

    let step = bench.call("keystore.signIn", json!({ "id": store })).await;
    assert_eq!(
        step["url"],
        "https://idp.example.com/dang-nhap?state=st-7&nonce=no-7"
    );
    let begun = store_server.requests();
    let begun = begun
        .iter()
        .find(|one| one.target() == "/v1/auth/oidc/oidc/auth_url")
        .unwrap();
    let begun: Value = serde_json::from_slice(&begun.body).unwrap();
    let callback = begun["redirect_uri"].as_str().unwrap().to_owned();
    let page =
        tokio::task::spawn_blocking(move || visit(&format!("{callback}?state=st-7&code=c1")))
            .await
            .unwrap();
    assert!(page.contains("200 OK"), "{page}");
    let report = sending.await.unwrap().unwrap();
    assert_eq!(report["state"], "answered", "{report}");
    assert_eq!(server.requests()[0].header("x-khoa"), Some(VALUE));
    assert_not_on_disk(bench.dir(), "phien-oidc");
}

#[tokio::test(flavor = "multi_thread")]
async fn refusing_to_sign_in_is_remembered_for_the_whole_run() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = json!({ "method": "password", "engine": "userpass", "username": "an" });
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": auth },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Ba" }))
        .await;
    for at in 0..3 {
        let mut doc = request(&format!("Số {at}"), server.url("/a"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        bench.add(Some(&collection), doc).await;
    }
    let mut events = bench.app.events();
    let params = json!({ "targets": [collection], "config": {} });
    bench.call("run.start", params).await;
    let mut asked = 0;
    loop {
        let envelope = events.next().await.unwrap();
        match envelope.event {
            AppEvent::Asked { ask } => {
                asked += 1;
                let answer = json!({ "id": ask.id, "answer": "deny" });
                bench.call("asks.answer", answer).await;
            }
            AppEvent::RunEnded { .. } => break,
            _ => {}
        }
    }
    assert_eq!(asked, 1);
    assert!(server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_pasted_while_the_request_waits_is_used_at_once() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": store_server.url(""), "auth": { "method": "token" } },
    });
    let added = bench.call("keystore.add", params).await;
    let store = added["id"].as_str().unwrap().to_owned();
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;

    let mut events = bench.app.events();
    let sending = tokio::spawn({
        let app = bench.app.clone();
        let workspace = bench.workspace.clone();
        let params = json!({ "send": "gui", "request": draft(server.url("/a")) });
        async move { app.call(Some(&workspace), "request.send", params).await }
    });
    let asked = heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
    assert_eq!(
        serde_json::to_value(asked).unwrap()["ask"]["about"]["step"],
        "token"
    );
    let answer = json!({ "id": store, "value": "hvs-token-vua-dan" });
    bench.call("keystore.answer", answer).await;
    let report = tokio::time::timeout(Duration::from_secs(10), sending)
        .await
        .expect("request phải đi tiếp, không hỏi lại")
        .unwrap()
        .unwrap();
    assert_eq!(report["state"], "answered", "{report}");
    let last = store_server.requests().pop().unwrap();
    assert_eq!(last.header("x-vault-token"), Some("hvs-token-vua-dan"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_field_does_not_spoil_the_other_items_of_the_same_secret() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;
    let wrong = json!({ "place": "kv2:secret:app/prod#khong-co" });
    link(&bench, &store, "Sai", wrong).await;
    let right = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", right).await;
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Hai" }))
        .await;
    for name in ["Sai", "Khóa prod"] {
        let mut doc = request(name, server.url("/a"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": format!("{{{{vault:{name}}}}}") }]);
        bench.add(Some(&collection), doc).await;
    }
    run(&bench, &collection).await;
    let sent = server.requests();
    assert_eq!(sent.len(), 1, "chỉ request dùng mục đúng được gửi");
    assert_eq!(sent[0].header("x-khoa"), Some(VALUE));
}
