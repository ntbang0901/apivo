//! WebSocket sessions seen from the UI.

use std::time::Duration;

use s1post_service::{AppEvent, ErrorCode};
use s1post_testkit::socket::SocketServer;
use serde_json::{Value, json};

use crate::support::{Bench, heard, leaks::assert_not_on_disk};

fn doc(url: impl Into<String>) -> Value {
    json!({ "kind": "websocket", "name": "Chợ giá", "url": url.into() })
}

fn with(mut doc: Value, key: &str, value: Value) -> Value {
    doc[key] = value;
    doc
}

async fn connect(bench: &Bench, session: &str, doc: Value) -> Value {
    let params = json!({ "session": session, "doc": doc, "place": {} });
    bench.call("socket.connect", params).await
}

async fn send(bench: &Bench, session: &str, kind: &str, text: &str) -> Value {
    let message = json!({ "type": kind, "text": text });
    let params = json!({ "session": session, "message": message, "place": {} });
    bench.call("socket.send", params).await
}

async fn disconnect(bench: &Bench, session: &str) {
    let params = json!({ "session": session });
    bench.call("socket.disconnect", params).await;
}

async fn view(bench: &Bench, session: &str) -> Value {
    let all = bench.call("socket.sessions", json!({})).await;
    let mut all = all.as_array().unwrap().iter();
    let found = all.find(|view| view["session"] == session);
    found.cloned().unwrap_or_default()
}

async fn rows(bench: &Bench, session: &str) -> Vec<Value> {
    let params = json!({ "log": session, "from": 0, "count": 1000 });
    let page = bench.call("live.page", params).await;
    page["rows"].as_array().unwrap().clone()
}

/// Each row as `side text`, plus the row state if any.
async fn lines(bench: &Bench, session: &str) -> Vec<String> {
    let line = |row: &Value| {
        let side = row["side"].as_str().unwrap();
        let text = row["preview"].as_str().unwrap();
        match row["state"].as_str().unwrap() {
            "" => format!("{side} {text}"),
            state => format!("{side} {text} [{state}]"),
        }
    };
    rows(bench, session).await.iter().map(line).collect()
}

async fn until<T>(what: &str, mut probe: impl AsyncFnMut() -> Option<T>) -> T {
    for _ in 0..500 {
        if let Some(found) = probe().await {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("waited forever without seeing {what}");
}

async fn line_with(bench: &Bench, session: &str, part: &str) -> String {
    until(part, async || {
        let lines = lines(bench, session).await;
        lines.into_iter().find(|line| line.contains(part))
    })
    .await
}

/// The full `/headers` answer about the request, lowercased.
async fn told(bench: &Bench, session: &str) -> String {
    let seq = until("the server's account", async || {
        let rows = rows(bench, session).await;
        let mut rows = rows.iter().rev();
        let told = rows.find(|row| row["side"] == "received" && row["kind"] == "json");
        told.map(|row| row["seq"].clone())
    })
    .await;
    let params = json!({ "log": session, "seq": seq });
    let message = bench.call("live.message", params).await;
    message["text"].as_str().unwrap().to_lowercase()
}

async fn state(bench: &Bench, session: &str, wanted: &str) -> Value {
    until(wanted, async || {
        let view = view(bench, session).await;
        (view["state"] == wanted).then_some(view)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_sends_and_receives() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let opened = connect(&bench, "a", doc(server.url("/echo"))).await;
    assert_eq!(opened["state"], "open", "{opened}");
    assert_eq!(opened["report"]["response"]["status"], 101);
    assert!(opened["since"].is_i64());

    let sent = send(&bench, "a", "text", "chào {{chuaCo}}").await;
    assert_eq!(sent["missing"], json!(["chuaCo"]));
    assert!(sent["seq"].is_u64());
    line_with(&bench, "a", "received chào").await;
    send(&bench, "a", "text", "").await;
    let ping = json!({ "session": "a" });
    bench.call("socket.ping", ping).await;
    line_with(&bench, "a", "the server replied after").await;
    assert_eq!(view(&bench, "a").await["heartbeat"]["pings"], 0);

    let params = json!({ "session": "a", "code": 4001, "reason": "xong việc" });
    bench.call("socket.disconnect", params).await;
    let closed = state(&bench, "a", "closed").await;
    assert_eq!(closed["closed"]["by"], "app");
    assert_eq!(closed["closed"]["code"], 4001);
    let lines = lines(&bench, "a").await;
    assert!(
        lines[0].starts_with("other Connected to ws://"),
        "{lines:?}"
    );
    assert_eq!(
        lines[1..3],
        ["sent chào {{chuaCo}}", "received chào {{chuaCo}}"]
    );
    assert!(
        lines.last().unwrap().contains("4001, xong việc"),
        "{lines:?}"
    );
    until("the closing handshake", async || {
        (server.closes() == [4001]).then_some(())
    })
    .await;

    let late = json!({ "session": "a", "message": { "text": "x" }, "place": {} });
    let error = bench.fails("socket.send", late).await;
    assert_eq!(error.message, "not connected");
}

#[tokio::test(flavor = "multi_thread")]
async fn binary_kinds_travel_as_bytes() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    connect(&bench, "a", doc(server.url("/echo"))).await;
    send(&bench, "a", "hex", "00 ff 80").await;
    send(&bench, "a", "json", "{\"a\":1").await;
    let rows = until("two messages back", async || {
        let rows = rows(&bench, "a").await;
        (rows.iter().filter(|row| row["side"] == "received").count() == 2).then_some(rows)
    })
    .await;
    let binary = |row: &&Value| row["kind"] == "hex" && row["size"] == 3;
    assert_eq!(rows.iter().filter(binary).count(), 2, "{rows:?}");

    let bad = json!({ "session": "a", "message": { "type": "hex", "text": "zz" }, "place": {} });
    let error = bench.fails("socket.send", bad).await;
    assert_eq!(error.code, ErrorCode::Invalid, "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_says_why_and_keeps_the_answer() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let refused = connect(&bench, "a", doc(server.url("/403"))).await;
    assert_eq!(refused["state"], "closed");
    assert_eq!(refused["report"]["state"], "failed");
    let message = refused["report"]["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("403") && message.contains("Authorization"),
        "{message}"
    );
    assert!(message.contains("Origin"), "{message}");
    assert_eq!(refused["report"]["response"]["status"], 403);
    assert!(rows(&bench, "a").await.is_empty());

    let silent = with(
        doc(server.url("/silent")),
        "settings",
        json!({ "timeoutMs": 200 }),
    );
    let timed_out = connect(&bench, "b", silent).await;
    assert_eq!(timed_out["report"]["error"]["code"], "ESOCKETTIMEDOUT");

    let wrong = connect(&bench, "c", doc(server.url("/wrong-accept"))).await;
    let message = wrong["report"]["error"]["message"].as_str().unwrap();
    assert!(message.contains("proxy"), "{message}");

    let empty = connect(&bench, "d", doc("")).await;
    assert_eq!(empty["state"], "closed");
    assert!(empty["report"]["error"].is_object(), "{empty}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_digest_challenge_is_answered_during_the_handshake() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let auth = json!({ "type": "digest", "username": "may", "password": "chung" });
    let locked = with(doc(server.url("/digest")), "auth", auth);
    let opened = connect(&bench, "a", locked).await;
    assert_eq!(opened["state"], "open", "{opened}");
    assert_eq!(opened["report"]["hops"].as_array().unwrap().len(), 2);
    let asked = server.requests();
    let proof = asked.last().unwrap().header("Authorization").unwrap();
    assert!(proof.starts_with("Digest username=\"may\""), "{proof}");
    disconnect(&bench, "a").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connecting_can_be_given_up() {
    let server = SocketServer::start();
    let bench = std::sync::Arc::new(Bench::new().await);
    let waiting = {
        let bench = bench.clone();
        let doc = with(
            doc(server.url("/silent")),
            "settings",
            json!({ "timeoutMs": 0 }),
        );
        tokio::spawn(async move { connect(&bench, "a", doc).await })
    };
    state(&bench, "a", "connecting").await;
    until("the request", async || {
        (!server.requests().is_empty()).then_some(())
    })
    .await;
    disconnect(&bench, "a").await;
    let given_up = waiting.await.unwrap();
    assert_eq!(given_up["state"], "closed");
    assert_eq!(given_up["report"]["state"], "cancelled");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_connection_is_retried_as_often_as_asked() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let retry = json!({ "reconnectAttempts": 2, "reconnectIntervalMs": 50 });
    connect(
        &bench,
        "a",
        with(doc(server.url("/cut")), "connection", retry.clone()),
    )
    .await;
    let done = state(&bench, "a", "closed").await;
    assert_eq!(done["closed"]["by"], "lost", "{done}");
    assert_eq!(server.requests().len(), 3);
    let lines = lines(&bench, "a").await;
    let again = lines
        .iter()
        .filter(|line| *line == "other Reconnected")
        .count();
    assert_eq!(again, 2, "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Connection lost, the server gave no reason"))
    );

    let polite = with(
        doc(server.url("/close?code=1000")),
        "connection",
        retry.clone(),
    );
    connect(&bench, "b", polite).await;
    let done = state(&bench, "b", "closed").await;
    assert_eq!(done["closed"]["by"], "server");
    assert_eq!(done["closed"]["code"], 1000);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(server.requests().len(), 4);

    let restart = with(
        doc(server.url("/close?code=1012&reason=b%E1%BA%A3o+tr%C3%AC")),
        "connection",
        retry,
    );
    connect(&bench, "c", restart).await;
    until("three connections", async || {
        (server.requests().len() == 7).then_some(())
    })
    .await;
    line_with(&bench, "c", "The server closed the connection: 1012").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_retry_is_told_as_the_reason_it_stopped() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let retry = json!({ "reconnectAttempts": 3, "reconnectIntervalMs": 50 });
    let target = with(doc(server.url("/expired")), "connection", retry);
    connect(&bench, "a", target).await;
    line_with(
        &bench,
        "a",
        "Could not connect yet: the server refused the connection (401)",
    )
    .await;
    let done = state(&bench, "a", "closed").await;
    assert_eq!(done["report"]["response"]["status"], 401, "{done}");
    assert!(done["closed"].is_null(), "{done}");
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_ping_does_not_wait_past_the_end_of_its_connection() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    connect(&bench, "a", doc(server.url("/mute"))).await;
    bench.call("socket.ping", json!({ "session": "a" })).await;
    state(&bench, "a", "closed").await;
    line_with(&bench, "a", "Ping [the server did not reply]").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_in_the_address_is_not_shown() {
    const TOKEN: &str = "gia-tri-kin-7c1e";
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let target = doc(server.url("/echo?token={{khoa}}&san=1"));
    let params = json!({ "session": "a", "doc": target, "place": { "trials": { "khoa": TOKEN } } });
    let opened = bench.call("socket.connect", params).await;
    let url = opened["url"].as_str().unwrap();
    assert!(url.ends_with("/echo?token=****&san=1"), "{url}");
    let lines = lines(&bench, "a").await;
    assert!(lines[0].ends_with("token=****&san=1"), "{lines:?}");
    assert!(server.requests()[0].target().contains(TOKEN));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_happened_later_carries_a_larger_step() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let opened = connect(&bench, "a", doc(server.url("/echo"))).await;
    connect(&bench, "a", doc(server.url("/echo"))).await;
    disconnect(&bench, "a").await;
    let closed = state(&bench, "a", "closed").await;
    let last = closed["step"].as_u64().unwrap();
    let mut steps = vec![0];
    while *steps.last().unwrap() < last {
        let event = heard(&mut events, |event| {
            matches!(event, AppEvent::SocketChanged { .. })
        })
        .await;
        steps.push(json!(event)["step"].as_u64().unwrap());
    }
    assert!(steps.is_sorted_by(|a, b| a < b), "{steps:?}");
    assert!(opened["step"].as_u64() < closed["step"].as_u64());
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_can_be_skipped_or_abandoned() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let slow = json!({ "reconnectAttempts": 5, "reconnectIntervalMs": 60000 });
    connect(
        &bench,
        "a",
        with(doc(server.url("/cut")), "connection", slow),
    )
    .await;
    let waiting = state(&bench, "a", "waiting").await;
    assert_eq!(waiting["retry"]["attempt"], 1);
    assert_eq!(waiting["retry"]["of"], 5);
    assert!(waiting["retry"]["at"].is_i64());

    bench.call("socket.retry", json!({ "session": "a" })).await;
    until("the second connection", async || {
        (server.requests().len() == 2).then_some(())
    })
    .await;
    until("waiting for the next one", async || {
        (view(&bench, "a").await["retry"]["attempt"] == 2).then_some(())
    })
    .await;
    disconnect(&bench, "a").await;
    let done = state(&bench, "a", "closed").await;
    assert_eq!(done["closed"]["by"], "app", "{done}");
    assert!(done["retry"].is_null());
}

#[tokio::test(flavor = "multi_thread")]
async fn connecting_again_keeps_the_messages() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    connect(&bench, "a", doc(server.url("/echo"))).await;
    send(&bench, "a", "text", "một").await;
    line_with(&bench, "a", "received một").await;
    let again = connect(&bench, "a", doc(server.url("/headers"))).await;
    assert_eq!(again["state"], "open");
    told(&bench, "a").await;
    let lines = lines(&bench, "a").await;
    assert!(lines.contains(&"received một".into()), "{lines:?}");
    assert!(lines.contains(&"other Reconnected".into()), "{lines:?}");
    until("the old connection closing", async || {
        (server.closes() == [1000]).then_some(())
    })
    .await;

    // Dropping the session waits for the goodbye, since the app may quit right after.
    let forget = json!({ "session": "a", "forget": true, "code": 1001 });
    bench.call("socket.disconnect", forget).await;
    assert_eq!(server.closes(), [1000, 1001]);
    assert!(rows(&bench, "a").await.is_empty());
    assert!(view(&bench, "a").await.is_null());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_more_than_twenty_connections_stay_open() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    for number in 0..20 {
        let opened = connect(&bench, &number.to_string(), doc(server.url("/echo"))).await;
        assert_eq!(opened["state"], "open");
    }
    let one_more = json!({ "session": "thừa", "doc": doc(server.url("/echo")), "place": {} });
    let error = bench.fails("socket.connect", one_more.clone()).await;
    assert_eq!(
        error.message,
        "20 connections are open. Disconnect some, then connect again"
    );
    // Reconnecting an open one does not count extra.
    connect(&bench, "3", doc(server.url("/echo"))).await;
    disconnect(&bench, "3").await;
    state(&bench, "3", "closed").await;
    bench.call("socket.connect", one_more).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_workspace_says_goodbye() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    connect(&bench, "a", doc(server.url("/echo"))).await;
    connect(&bench, "b", doc(server.url("/echo"))).await;
    bench.call("workspace.close", json!({})).await;
    until("two handshakes", async || {
        (server.closes() == [1001, 1001]).then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_the_workspace_leaves_no_connection_behind() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    connect(&bench, "a", doc(server.url("/echo"))).await;
    let new = bench.dir().join("chỗ mới/kho");
    let params = json!({ "id": bench.workspace, "path": new });
    bench.call("workspace.move", params).await;
    until("the handshake", async || {
        (server.closes() == [1001]).then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_too_big_ends_the_connection() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let small = json!({ "maxMessageMb": 1, "reconnectAttempts": 3 });
    let url = server.url("/flood?n=1&size=2000000");
    connect(&bench, "a", with(doc(url), "connection", small)).await;
    let done = state(&bench, "a", "closed").await;
    assert_eq!(done["closed"]["by"], "tooBig", "{done}");
    assert_eq!(
        done["closed"]["reason"],
        "A 2 MB message is over the 1 MB limit, so the connection was closed"
    );
    assert_eq!(server.requests().len(), 1);

    let small = json!({ "maxMessageMb": 1 });
    connect(
        &bench,
        "b",
        with(doc(server.url("/echo")), "connection", small),
    )
    .await;
    let large = "x".repeat(1024 * 1024 + 1);
    let params = json!({ "session": "b", "message": { "text": large }, "place": {} });
    let error = bench.fails("socket.send", params).await;
    assert!(
        error.message.contains("over the 1 MB limit"),
        "{}",
        error.message
    );
    assert_eq!(view(&bench, "b").await["state"], "open");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vaulted_value_is_held_back_and_never_shown() {
    const VALUE: &str = "gia-tri-kin-9f3a2b";
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let item = json!({ "name": "Khóa", "value": VALUE, "domains": ["may-khac.example"] });
    bench.call("vault.add", item).await;
    connect(&bench, "a", doc(server.url("/echo"))).await;

    let barred = send(&bench, "a", "text", "khóa {{vault:Khóa}}").await;
    assert!(barred["seq"].is_null(), "{barred}");
    assert_eq!(barred["barred"]["name"], "Khóa");
    assert_eq!(view(&bench, "a").await["state"], "open");

    let allow = json!({ "name": "Khóa", "host": barred["barred"]["host"] });
    bench.call("vault.allow", allow).await;
    let sent = send(&bench, "a", "text", "khóa {{vault:Khóa}}").await;
    assert!(sent["seq"].is_u64(), "{sent}");
    line_with(&bench, "a", "received khóa ****").await;

    let shown = json!(rows(&bench, "a").await).to_string();
    assert!(!shown.contains(VALUE), "{shown}");
    // After reconnecting old messages are still masked.
    connect(&bench, "a", doc(server.url("/echo"))).await;
    let shown = json!(rows(&bench, "a").await).to_string();
    assert!(!shown.contains(VALUE), "{shown}");
    let file = bench.dir().join("tin.jsonl");
    let save = json!({ "log": "a", "path": file });
    bench.call("live.save", save).await;
    let console = bench.call("console.list", json!({})).await.to_string();
    assert!(!console.contains(VALUE), "{console}");
    assert_not_on_disk(bench.dir(), VALUE);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_address_takes_what_the_collection_gives() {
    let server = SocketServer::start();
    let bench = Bench::new().await;
    let script = json!({
        "beforeRequest": "pm.collectionVariables.set('duong', 'headers')",
        "afterResponse": "throw new Error('không được chạy')",
    });
    let collection = json!({
        "kind": "collection",
        "name": "API",
        "variables": [{ "name": "duong", "value": "403" }],
        "auth": { "type": "bearer", "token": "the-cua-api" },
        "scripts": script,
    });
    let parent = bench.add(None, collection).await;
    let target = doc(format!("{}/{{{{duong}}}}", server.url("")));
    let target = with(
        target,
        "connection",
        json!({ "protocols": ["gia.{{phienBan}}"] }),
    );
    let params = json!({
        "session": "a",
        "doc": target,
        "place": { "parent": parent, "trials": { "phienBan": "v2" } },
    });
    let opened = bench.call("socket.connect", params).await;
    assert_eq!(opened["state"], "open", "{opened}");
    assert!(opened["protocol"].is_null());
    let headers = told(&bench, "a").await;
    assert!(headers.contains("bearer the-cua-api"), "{headers}");
    assert!(headers.contains("gia.v2"), "{headers}");
    let console = bench.call("console.list", json!({})).await.to_string();
    assert!(console.contains("Connected to"), "{console}");

    let skip = json!({ "beforeRequest": "pm.execution.skipRequest()" });
    let folder = json!({ "kind": "folder", "name": "Bỏ", "scripts": skip });
    let folder = bench.add(Some(&parent), folder).await;
    let params = json!({
        "session": "b",
        "doc": doc(server.url("/echo")),
        "place": { "parent": folder },
    });
    let skipped = bench.call("socket.connect", params).await;
    assert_eq!(skipped["state"], "closed");
    assert_eq!(skipped["report"]["state"], "skipped", "{skipped}");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_and_questions_know_it_is_a_socket() {
    let bench = Bench::new().await;
    let headers = json!([{ "name": "connection", "value": "close" }]);
    let mut target = with(doc("ws://may.example/{{?phong}}"), "headers", headers);
    target["message"] = json!({ "text": "mã {{?otp}}" });
    let asked = bench
        .call("request.questions", json!({ "doc": target }))
        .await;
    let names: Vec<_> = asked
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["name"])
        .collect();
    assert_eq!(names, ["phong", "otp"], "{asked}");

    let preview = bench
        .call("request.preview", json!({ "doc": target }))
        .await;
    let shown: Vec<_> = preview["headers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|header| {
            format!(
                "{}: {}",
                header["name"].as_str().unwrap(),
                header["value"].as_str().unwrap()
            )
        })
        .collect();
    assert!(shown.contains(&"Connection: Upgrade".into()), "{shown:?}");
    assert!(shown.contains(&"Upgrade: websocket".into()), "{shown:?}");
    assert!(
        shown.contains(&"Sec-WebSocket-Version: 13".into()),
        "{shown:?}"
    );
    assert!(
        !shown.iter().any(|line| line.ends_with("close")),
        "{shown:?}"
    );
}
