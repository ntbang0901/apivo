//! External secret stores seen from the UI, with a fake Vault.

use std::{
    fs,
    time::{Duration, Instant},
};

use s1post_service::{AppEvent, ErrorCode};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{
    Bench, heard,
    leaks::{assert_not_on_disk, assert_nowhere},
    request,
};

pub(crate) const VALUE: &str = "gia-tri+rat/kin 7c1e";
/// Another field of the same secret: the app cannot know to mask it, so it must be written nowhere.
const OTHER: &str = "truong-khac-b81f";

pub(crate) fn kv2(value: &str) -> Reply {
    Reply::json(&json!({ "data": { "data": { "password": value, "note": OTHER } } }))
}

/// A fake Vault with one KV 2 secret at `secret/app/prod`, each read returning the next value.
pub(crate) fn vault_server(values: &[&str]) -> Server {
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

pub(crate) async fn connect(bench: &Bench, address: &str, auth: Value) -> String {
    let params = json!({
        "name": "Vault công ty",
        "config": { "kind": "hashiCorp", "address": address, "auth": auth },
        "credentials": { "token": "hvs-token-thu" },
    });
    let added = bench.call("keystore.add", params).await;
    added["id"].as_str().unwrap().into()
}

pub(crate) async fn link(bench: &Bench, store: &str, name: &str, extra: Value) -> String {
    let mut params = json!({ "name": name, "store": store, "place": "secret/app/prod#password" });
    let fields = extra.as_object().unwrap().clone();
    params.as_object_mut().unwrap().extend(fields);
    let added = bench.call("vault.link", params).await;
    added["id"].as_str().unwrap().into()
}

pub(crate) async fn linked_vault(bench: &Bench, server: &Server) -> String {
    let store = connect(bench, &server.url(""), json!({ "method": "token" })).await;
    link(bench, &store, "Khóa prod", json!({})).await;
    store
}

pub(crate) fn draft(url: impl Into<String>) -> Value {
    json!({ "doc": {
        "name": "Nháp", "method": "GET", "url": url.into(),
        "headers": [{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }],
    } })
}

pub(crate) fn reads(server: &Server) -> usize {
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
    assert_nowhere(preview.to_string().as_bytes(), VALUE, "preview");
    assert_eq!(reads(&store_server), 0, "a preview must not call the store");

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
    assert_eq!(
        reads(&store_server),
        1,
        "within the keep time it is not fetched again"
    );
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
async fn a_send_tells_which_store_it_is_waiting_for() {
    let store_server = vault_server(&[VALUE]);
    let server = Server::start();
    let bench = Bench::new().await;
    linked_vault(&bench, &store_server).await;
    let mut events = bench.app.events();
    let waits = |event: &AppEvent, over: bool| {
        matches!(event, AppEvent::ReadingStore { store, done, send }
            if store == "Vault công ty" && *done == over && !send.is_empty())
    };
    bench.send(draft(server.url("/"))).await;
    heard(&mut events, |event| waits(event, false)).await;
    heard(&mut events, |event| waits(event, true)).await;

    // A held value needs no waiting.
    let mut events = bench.app.events();
    bench.send(draft(server.url("/"))).await;
    let mark = json!({ "name": "đánh dấu", "value": "x" });
    bench.call("vault.add", mark).await;
    let next = |event: &AppEvent| waits(event, false) || matches!(event, AppEvent::VaultChanged);
    let told = heard(&mut events, next).await;
    assert!(matches!(told, AppEvent::VaultChanged), "{told:?}");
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
    assert_eq!(
        server.requests().len(),
        2,
        "it does not send again by itself"
    );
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
    assert!(message.contains("sealed"), "{message}");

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

    // Next time it starts over.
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
            .contains("comes from an external store"),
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
async fn a_store_never_keeps_its_old_key_at_a_new_address_when_saving_is_cut_short() {
    let store_server = vault_server(&[VALUE]);
    let bench = Bench::new().await;
    let store = linked_vault(&bench, &store_server).await;
    let db = rusqlite::Connection::open(bench.data_dir().join("s1post.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER full_disk BEFORE UPDATE OF sealed ON vault_store
         BEGIN SELECT raise(ABORT, 'disk full'); END",
    )
    .unwrap();

    let before = bench.call("keystore.list", json!({})).await["stores"][0].clone();
    let mut config = before["config"].clone();
    config["address"] = json!("https://elsewhere.test");
    bench
        .fails("keystore.change", json!({ "id": store, "config": config }))
        .await;
    let after = bench.call("keystore.list", json!({})).await["stores"][0].clone();
    assert_eq!(after["filled"], json!(["token"]));
    assert_eq!(after["config"], before["config"]);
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
    assert!(message.contains("was deleted"), "{message}");
    assert_eq!(
        bench.call("vault.list", json!({})).await[0]["storeName"],
        Value::Null
    );
    bench.call("keystore.restore", json!({ "id": store })).await;
    let report = bench.send(draft(server.url("/b"))).await;
    assert_eq!(report["state"], "answered", "{report}");

    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed["stores"][0]["filled"], json!(["token"]));
    assert_eq!(listed["stores"][0]["items"], 1);
    assert_nowhere(
        listed.to_string().as_bytes(),
        "hvs-token-thu",
        "danh sách kho",
    );
    let mut config = listed["stores"][0]["config"].clone();
    config["address"] = json!("https://noi-khac.vi-du.vn");
    let changed = bench
        .call("keystore.change", json!({ "id": store, "config": config }))
        .await;
    assert_eq!(changed["cleared"], true);
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(
        listed["stores"][0]["filled"],
        json!([]),
        "the old key must not be sent to another host"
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
    assert_eq!(
        sent.len(),
        1,
        "only a request using the right item may be sent"
    );
    assert_eq!(sent[0].header("x-khoa"), Some(VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_from_a_newer_version_does_not_hide_the_others() {
    let store_server = vault_server(&[VALUE]);
    let bench = Bench::new().await;
    linked_vault(&bench, &store_server).await;
    let database = rusqlite::Connection::open(bench.data_dir().join("s1post.db")).unwrap();
    database
        .execute(
            "INSERT INTO vault_store (id, name, kind, config, updated_at)
             VALUES ('x', 'Kho mới', 'azure', '{\"remember\":true,\"kind\":\"azure\"}', 1)",
            [],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO vault_item (id, name, note, domains, enabled, updated_at, store, place)
             VALUES ('y', 'Từ kho mới', '', '[]', 1, 1, 'x', 'a')",
            [],
        )
        .unwrap();
    let listed = bench.call("keystore.list", json!({})).await;
    assert_eq!(listed["stores"].as_array().unwrap().len(), 1);
    assert_eq!(listed["unreadable"], json!(["Kho mới"]));
    let items = bench.call("vault.list", json!({})).await;
    assert_eq!(items.as_array().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_does_not_drop_a_value_it_has_just_fetched_again() {
    let store_server = vault_server(&["mat-khau-cu-3333", "mat-khau-moi-4444"]);
    let server = Server::start();
    server.reply("/a", Reply::new(401));
    let bench = Bench::new().await;
    // The first send uses the value fetched before the run; later ones the refetched value.
    bench.app.use_stale_after(Duration::from_millis(400));
    linked_vault(&bench, &store_server).await;
    bench.send(draft(server.url("/truoc"))).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Bốn" }))
        .await;
    for at in 0..4 {
        let mut doc = request(&format!("Số {at}"), server.url("/a"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        bench.add(Some(&collection), doc).await;
    }
    run(&bench, &collection).await;
    assert_eq!(server.requests().len(), 5);
    assert_eq!(reads(&store_server), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn trying_a_place_reads_the_store_once_even_when_nothing_is_kept() {
    let store_server = vault_server(&[VALUE]);
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;
    let change = json!({ "change": { "vault": { "storeCacheMin": 0 } } });
    bench.call("settings.change", change).await;
    let tried = json!({ "store": store, "place": "kv2:secret:app/prod#password" });
    let tried = bench.call("vault.tryPlace", tried).await;
    assert_eq!(tried["fields"], json!(["password", "note"]));
    assert_eq!(reads(&store_server), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_with_many_secrets_reads_them_side_by_side() {
    const SLOW: Duration = Duration::from_millis(250);
    let store_server = Server::start();
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;
    let mut headers = vec![];
    for at in 0..8 {
        let path = format!("/v1/secret/data/nhieu/{at}");
        store_server.reply(&path, kv2(&format!("gia-tri-so-{at}")).delay(SLOW));
        let place = json!({ "place": format!("kv2:secret:nhieu/{at}#password") });
        link(&bench, &store, &format!("Khóa {at}"), place).await;
        headers.push(
            json!({ "name": format!("X-{at}"), "value": format!("{{{{vault:Khóa {at}}}}}") }),
        );
    }
    let server = Server::start();
    let mut request = draft(server.url("/a"));
    request["doc"]["headers"] = json!(headers);
    let started = Instant::now();
    let report = bench.send(request).await;
    assert_eq!(report["state"], "answered", "{report}");
    assert!(started.elapsed() < SLOW * 4, "{:?}", started.elapsed());
    assert_eq!(server.requests()[0].header("x-7"), Some("gia-tri-so-7"));
}
