use std::{sync::Arc, time::Duration};

use apivo_inspect::payload::PayloadKind;
use apivo_local::FileKey;
use apivo_runner::Redactor;
use bytes::Bytes;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{Log, MAX_BYTES, MAX_MESSAGES, NewMessage, Side};
use crate::{App, AppEvent, Events, Options, Shell, ctx::Ctx};

struct Bench {
    ctx: Ctx,
    workspace: String,
    events: Events,
    dir: TempDir,
}

impl Bench {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("may-nay");
        let app = App::start(Options {
            key: Arc::new(FileKey(data_dir.join("key"))),
            data_dir,
            shell: Shell::Off,
            program: None,
            bin_dirs: vec![],
        })
        .unwrap();
        let params = json!({ "path": dir.path().join("kho"), "name": "Kho" });
        let info = app.call(None, "workspace.create", params).await.unwrap();
        let workspace = info["id"].as_str().unwrap().to_owned();
        let events = app.events();
        let ctx = Ctx {
            monitor: None,
            agent: None,
            space: app.space(&workspace),
            app,
        };
        Self {
            ctx,
            workspace,
            events,
            dir,
        }
    }

    fn log(&self) -> Log {
        self.ctx
            .space()
            .unwrap()
            .logs
            .open(&self.ctx, "phiên")
            .unwrap()
    }

    async fn call(&self, method: &str, params: Value) -> Value {
        let result = self.try_call(method, params).await;
        result.unwrap_or_else(|message| panic!("{method}: {message}"))
    }

    async fn try_call(&self, method: &str, params: Value) -> Result<Value, String> {
        let app = &self.ctx.app;
        let result = app.call(Some(&self.workspace), method, params).await;
        result.map_err(|error| error.message)
    }

    async fn page(&self, filter: Value, from: u64, count: u32) -> Value {
        let params = json!({ "log": "phiên", "filter": filter, "from": from, "count": count });
        self.call("live.page", params).await
    }
}

fn received(text: &str) -> NewMessage {
    NewMessage::new(Side::Received, PayloadKind::Text, text.to_owned())
}

fn labelled(side: Side, label: &str, text: &str) -> NewMessage {
    NewMessage {
        label: label.into(),
        ..NewMessage::new(side, PayloadKind::Text, text.to_owned())
    }
}

fn previews(page: &Value) -> Vec<&str> {
    let rows = page["rows"].as_array().unwrap().iter();
    rows.map(|row| row["preview"].as_str().unwrap()).collect()
}

fn counts(page: &Value) -> (u64, u64, u64) {
    let count = |key: &str| page[key].as_u64().unwrap();
    (count("total"), count("base"), count("dropped"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_is_counted_from_the_first_message_of_the_session() {
    let bench = Bench::new().await;
    let empty = bench.page(json!({}), 0, 10).await;
    assert_eq!(counts(&empty), (0, 0, 0));

    let log = bench.log();
    let long = "đ".repeat(1000);
    for text in ["một", "hai 👋", "", long.as_str()] {
        log.push(received(text));
    }
    let page = bench.page(json!({}), 1, 2).await;
    assert_eq!(previews(&page), ["hai 👋", ""]);
    assert_eq!(counts(&page), (4, 0, 0));
    assert_eq!(page["oldest"], 1);
    assert_eq!(page["rows"][0]["seq"], 2);
    assert_eq!(page["rows"][0]["side"], "received");
    assert_eq!(page["rows"][0]["size"], 8);
    let last = bench.page(json!({}), 3, 100).await;
    assert_eq!(previews(&last)[0].chars().count(), 400);
    assert_eq!(last["rows"][0]["size"], 2000);
}

#[tokio::test(flavor = "multi_thread")]
async fn old_messages_leave_without_moving_the_others() {
    let bench = Bench::new().await;
    let log = bench.log();
    let side = |n: usize| {
        if n.is_multiple_of(2) {
            Side::Sent
        } else {
            Side::Received
        }
    };
    for n in 0..10 {
        log.push(labelled(side(n), "", &n.to_string()));
    }
    let sent = json!({ "side": "sent" });
    let before = bench.page(sent.clone(), 2, 2).await;
    assert_eq!(previews(&before), ["4", "6"]);
    assert_eq!(counts(&before), (5, 0, 0));

    for n in 10..MAX_MESSAGES + 3 {
        log.push(labelled(side(n), "", &n.to_string()));
    }
    let after = bench.page(sent, 2, 2).await;
    assert_eq!(previews(&after), ["4", "6"]);
    assert_eq!(counts(&after), (50_002, 2, 3));
    assert!(previews(&bench.page(json!({}), 0, 3).await).is_empty());
    let all = bench.page(json!({}), 3, 2).await;
    assert_eq!(previews(&all), ["3", "4"]);
    assert_eq!(counts(&all), (100_003, 3, 3));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_newest_message_stays_even_when_it_is_over_the_limit_alone() {
    let bench = Bench::new().await;
    let log = bench.log();
    log.push(received("nhỏ"));
    let huge = Bytes::from(vec![b'a'; MAX_BYTES + 1]);
    log.push(NewMessage::new(Side::Received, PayloadKind::Text, huge));
    let page = bench.page(json!({}), 0, 10).await;
    assert_eq!(counts(&page), (2, 1, 1));
    assert_eq!(page["rows"][0]["size"], MAX_BYTES + 1);
    log.push(received("sau"));
    let page = bench.page(json!({}), 0, 10).await;
    assert_eq!(previews(&page), ["sau"]);
    assert_eq!(counts(&page), (3, 2, 2));
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_are_filtered_by_direction_label_and_words() {
    let bench = Bench::new().await;
    let log = bench.log();
    log.push(labelled(Side::Sent, "đăng ký", "kênh giá"));
    log.push(labelled(Side::Received, "giá", "ĐƠN HÀNG 1"));
    log.push(NewMessage {
        tags: vec![("topic".into(), "Kho/Đơn Hàng".into())],
        ..labelled(Side::Received, "nhịp", "ping")
    });
    log.push(labelled(Side::Other, "", "đã nối"));
    let found = async |filter: Value| {
        let page = bench.page(filter, 0, 10).await;
        previews(&page).join("|")
    };
    assert_eq!(
        found(json!({ "text": "đơn hàng" })).await,
        "ĐƠN HÀNG 1|ping"
    );
    assert_eq!(found(json!({ "text": "ĐĂNG" })).await, "kênh giá");
    assert_eq!(found(json!({ "side": "other" })).await, "đã nối");
    assert_eq!(
        found(json!({ "labels": ["giá", "nhịp"] })).await,
        "ĐƠN HÀNG 1|ping"
    );
    let hidden = json!({ "hiddenLabels": ["nhịp", ""], "side": "received" });
    assert_eq!(found(hidden.clone()).await, "ĐƠN HÀNG 1");
    // An asked filter only examines new messages, even after many other filters.
    log.push(labelled(Side::Received, "giá", "giá mới"));
    assert_eq!(found(hidden).await, "ĐƠN HÀNG 1|giá mới");
    assert_eq!(found(json!({ "text": "" })).await.split('|').count(), 5);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_is_read_whole_in_pieces() {
    let bench = Bench::new().await;
    let log = bench.log();
    log.push(NewMessage {
        at: Some(1_000),
        ..received("đầu")
    });
    let json = NewMessage::new(Side::Received, PayloadKind::Json, "{\"a\":1}".to_owned());
    let seq = log.push(NewMessage {
        at: Some(2_204),
        ..json
    });
    let read = bench
        .call("live.message", json!({ "log": "phiên", "seq": seq }))
        .await;
    assert_eq!(
        read,
        json!({ "kind": "json", "text": "{\"a\":1}", "cut": false, "size": 7, "sincePrevious": 1204 })
    );
    let part = json!({ "log": "phiên", "seq": seq, "limit": 3 });
    let part = bench.call("live.message", part).await;
    assert_eq!(
        (&part["text"], &part["cut"], &part["size"]),
        (&json!("{\"a"), &json!(true), &json!(7))
    );
    let gone = bench
        .try_call("live.message", json!({ "log": "phiên", "seq": 99 }))
        .await;
    assert_eq!(gone.unwrap_err(), "this message was dropped to make room");
}

#[tokio::test(flavor = "multi_thread")]
async fn values_from_the_vault_never_leave() {
    let bench = Bench::new().await;
    let log = bench.log();
    let mut vaulted = Redactor::new();
    vaulted.hide_encoded("mật\"khẩu-9");
    let escaped = r#"{"k":"m\u1eadt\"kh\u1ea9u-9"}"#;
    let plain = r#"{"k":"mật\"khẩu-9","n":"mật"}"#;
    log.push(received("trước khi biết bí mật: mật\"khẩu-9"));
    log.protect(vaulted);
    log.push(labelled(Side::Sent, "mật\"khẩu-9", escaped));
    log.push(NewMessage {
        tags: vec![("key".into(), "mật\"khẩu-9".into())],
        state: "mật\"khẩu-9".into(),
        ..received(plain)
    });
    let mut binary = vec![0xff, 0x00];
    binary.extend("mật\"khẩu-9".as_bytes());
    log.push(NewMessage::new(Side::Received, PayloadKind::Hex, binary));

    let page = bench.page(json!({}), 0, 10).await;
    let mut shown = page.to_string();
    for seq in 1..=4 {
        let params = json!({ "log": "phiên", "seq": seq });
        shown += &bench.call("live.message", params).await.to_string();
    }
    let file = bench.dir.path().join("tin.jsonl");
    bench
        .call("live.save", json!({ "log": "phiên", "path": file }))
        .await;
    shown += &std::fs::read_to_string(&file).unwrap();
    for seq in 1..=3 {
        let params = json!({ "log": "phiên", "seq": seq, "path": file });
        bench.call("live.save", params).await;
        shown += &std::fs::read_to_string(&file).unwrap();
    }
    assert!(
        !shown.contains("u1ea9") && !shown.contains("khẩu-9"),
        "{shown}"
    );
    assert!(shown.contains("****"), "{shown}");
    let params = json!({ "log": "phiên", "seq": 4, "path": file });
    let refused = bench.try_call("live.save", params).await.unwrap_err();
    assert!(
        refused.starts_with("this message holds a vault value"),
        "{refused}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_message_keeps_its_bytes_and_many_become_lines() {
    let bench = Bench::new().await;
    let log = bench.log();
    log.push(NewMessage {
        at: Some(1_735_787_045_678),
        tags: vec![("qos".into(), "1".into())],
        state: "chờ xác nhận".into(),
        pair: Some(2),
        ..labelled(Side::Sent, "giá", "dòng 1\ndòng 2")
    });
    let binary = vec![0, 159, 146, 150];
    log.push(NewMessage {
        at: Some(0),
        ..NewMessage::new(Side::Received, PayloadKind::Hex, binary.clone())
    });
    let file = bench.dir.path().join("tin");
    bench
        .call(
            "live.save",
            json!({ "log": "phiên", "seq": 2, "path": file }),
        )
        .await;
    assert_eq!(std::fs::read(&file).unwrap(), binary);
    bench
        .call("live.save", json!({ "log": "phiên", "path": file }))
        .await;
    let text = std::fs::read_to_string(&file).unwrap();
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        lines,
        [
            json!({ "seq": 1, "time": "2025-01-02T03:04:05.678Z", "side": "sent", "label": "giá",
                "tags": [["qos", "1"]], "type": "text", "text": "dòng 1\ndòng 2",
                "state": "chờ xác nhận", "pair": 2 }),
            json!({ "seq": 2, "time": "1970-01-01T00:00:00.000Z", "side": "received",
                "type": "hex", "base64": "AJ+Slg==" }),
        ]
    );
    let params = json!({ "log": "phiên", "filter": { "side": "sent" }, "path": file });
    bench.call("live.save", params).await;
    assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn cleared_messages_come_back_until_the_next_clear() {
    let bench = Bench::new().await;
    let log = bench.log();
    let first = log.push(received("một"));
    let all = async || previews(&bench.page(json!({}), 0, 10).await).join("|");
    let name = json!({ "log": "phiên" });
    bench.call("live.clear", name.clone()).await;
    assert_eq!(all().await, "");
    // A confirmation arriving after clearing is still recorded.
    log.mark(first, "đã nhận");
    let second = log.push(received("hai"));
    assert_eq!(second, first + 1);
    assert_eq!(bench.call("live.restore", name.clone()).await, true);
    assert_eq!(all().await, "một|hai");
    assert_eq!(
        bench.page(json!({}), 0, 1).await["rows"][0]["state"],
        "đã nhận"
    );
    assert_eq!(bench.call("live.restore", name.clone()).await, false);

    bench.call("live.clear", name.clone()).await;
    // Clearing again while empty loses none of the earlier cleared messages.
    bench.call("live.clear", name.clone()).await;
    assert_eq!(bench.call("live.restore", name).await, true);
    assert_eq!(all().await, "một|hai");
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_are_told_in_batches_without_content() {
    let mut bench = Bench::new().await;
    let log = bench.log();
    for n in 0..50 {
        log.push(received(&n.to_string()));
    }
    let next = async |events: &mut Events| loop {
        let heard = tokio::time::timeout(Duration::from_secs(5), events.next());
        if let AppEvent::LiveChanged {
            log,
            total,
            last,
            dropped,
        } = heard.await.unwrap().unwrap().event
        {
            return (log, total, last, dropped);
        }
    };
    assert_eq!(
        next(&mut bench.events).await,
        ("phiên".to_owned(), 50, 50, 0)
    );
    log.mark(1, "đã nhận");
    assert_eq!(
        next(&mut bench.events).await,
        ("phiên".to_owned(), 50, 50, 0)
    );
    let quiet = tokio::time::timeout(Duration::from_millis(400), bench.events.next()).await;
    assert!(
        quiet.is_err(),
        "nothing changed, so nothing more is announced"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn names_and_tags_count_towards_the_size_limit() {
    let bench = Bench::new().await;
    let log = bench.log();
    let heavy = |label: &str| NewMessage {
        tags: vec![("x".into(), "y".repeat(MAX_BYTES / 2))],
        ..labelled(Side::Received, label, "")
    };
    for label in ["một", "hai", "ba"] {
        log.push(heavy(label));
    }
    let page = bench.page(json!({}), 0, 10).await;
    assert_eq!(counts(&page), (3, 2, 2));
    assert_eq!(page["rows"][0]["label"], "ba");
}
