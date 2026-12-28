//! Progressive responses: readable before complete, stoppable, and masked as when complete.

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::mpsc,
    thread,
};

use s1post_service::{AppEvent, Events};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

/// The server sends headers at once, then chunks as the test feeds them. Dropping the sender ends
/// the body.
pub(crate) struct Feed {
    pub url: String,
    pieces: Option<mpsc::Sender<Vec<u8>>>,
}

impl Feed {
    pub fn start(content_type: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/dong", listener.local_addr().unwrap());
        let (pieces, waiting) = mpsc::channel::<Vec<u8>>();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nTransfer-Encoding: chunked\r\n\r\n"
            );
            stream.write_all(head.as_bytes()).unwrap();
            for piece in waiting {
                let mut chunk = format!("{:x}\r\n", piece.len()).into_bytes();
                chunk.extend(piece);
                chunk.extend(b"\r\n");
                if stream.write_all(&chunk).is_err() {
                    return;
                }
            }
            let _ = stream.write_all(b"0\r\n\r\n");
        });
        Self {
            url,
            pieces: Some(pieces),
        }
    }

    pub fn push(&self, piece: impl AsRef<[u8]>) {
        let pieces = self.pieces.as_ref().unwrap();
        pieces.send(piece.as_ref().to_vec()).unwrap();
    }

    pub fn close(&mut self) {
        self.pieces = None;
    }
}

/// Waits until what arrived is this long, then returns the event.
async fn received(events: &mut Events, at_least: u64) -> (String, u64) {
    let enough =
        |event: &AppEvent| matches!(event, AppEvent::Receiving { bytes, .. } if *bytes >= at_least);
    let AppEvent::Receiving { id, events, .. } = heard(events, enough).await else {
        unreachable!()
    };
    (id, events)
}

fn sending(bench: &Bench, doc: Value) -> tokio::task::JoinHandle<Value> {
    let app = bench.app.clone();
    let workspace = bench.workspace.clone();
    let params = json!({ "send": "gui", "request": { "doc": doc } });
    tokio::spawn(async move {
        app.call(Some(&workspace), "request.send", params)
            .await
            .unwrap()
    })
}

fn view(id: &str, content_type: &str) -> Value {
    json!({ "id": id, "contentType": content_type })
}

async fn event_data(bench: &Bench, id: &str) -> Vec<String> {
    let params = json!({ "view": view(id, "text/event-stream"), "from": 0, "count": 100 });
    let page = bench.call("response.events", params).await;
    let page = page["page"].as_array().unwrap().clone();
    page.iter()
        .map(|event| event["data"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn events_are_readable_while_the_server_is_still_sending_and_stopping_keeps_them() {
    let feed = Feed::start("text/event-stream");
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let mut doc = request("Dòng", feed.url.clone());
    doc["scripts"] = json!({ "afterResponse":
        "pm.test('có phần đầu', () => pm.expect(pm.response.text()).to.include('một'));" });
    let running = sending(&bench, doc);
    feed.push("data: một\n\n");
    let (id, _) = received(&mut events, 1).await;
    let incoming = bench.call("response.incoming", json!({ "id": id })).await;
    assert_eq!(incoming["response"]["status"], 200);
    assert_eq!(incoming["response"]["language"], "events");
    assert_eq!(incoming["textual"], true);
    assert_eq!(event_data(&bench, &id).await, ["một"]);
    let tail = bench
        .call("response.tail", json!({ "id": id, "from": 0 }))
        .await;
    assert_eq!(tail["text"], "data: một\n\n");

    feed.push("event: xong\ndata: hai\n\n");
    received(&mut events, tail["next"].as_u64().unwrap() + 1).await;
    let next = json!({ "id": id, "from": tail["next"] });
    let more = bench.call("response.tail", next).await;
    assert_eq!(more["text"], "event: xong\ndata: hai\n\n");

    let stop = json!({ "send": "gui" });
    assert_eq!(bench.call("request.stop", stop.clone()).await, true);
    let report = running.await.unwrap();
    assert_eq!(report["id"], id.as_str());
    assert_eq!(report["state"], "answered");
    assert_eq!(report["response"]["cut"]["by"], "stopped");
    assert_eq!(report["tests"][0]["state"], "passed", "{}", report["tests"]);
    assert_eq!(event_data(&bench, &id).await, ["một", "hai"]);
    assert_eq!(bench.call("request.stop", stop).await, false);
    assert_eq!(bench.call("response.tail", next_of(&id)).await, Value::Null);

    let opened = bench
        .call("history.open", json!({ "id": report["history"] }))
        .await;
    let kept = opened["report"]["id"].as_str().unwrap().to_owned();
    assert_eq!(opened["report"]["response"]["cut"]["by"], "stopped");
    assert_eq!(event_data(&bench, &kept).await, ["một", "hai"]);
    let params = json!({ "view": view(&kept, "text/event-stream"), "from": 0, "count": 1 });
    let page = bench.call("response.events", params).await;
    assert!(page["page"][0]["at"].is_number(), "{page}");
}

fn next_of(id: &str) -> Value {
    json!({ "id": id, "from": 0 })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_that_ends_by_itself_is_not_marked_as_cut() {
    let mut feed = Feed::start("application/x-ndjson");
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let running = sending(&bench, request("Dòng", feed.url.clone()));
    // A multibyte character cut in half still comes out right.
    let line = "{\"chữ\":\"ấy\"}\n".as_bytes();
    feed.push(&line[..5]);
    feed.push(&line[5..]);
    let (id, _) = received(&mut events, line.len() as u64).await;
    let tail = bench.call("response.tail", next_of(&id)).await;
    assert_eq!(tail["text"], "{\"chữ\":\"ấy\"}\n");
    feed.close();
    let report = running.await.unwrap();
    assert_eq!(report["response"]["cut"], Value::Null);
    assert_eq!(report["response"]["size"], line.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vault_value_split_between_two_pieces_is_masked() {
    let feed = Feed::start("text/event-stream");
    let bench = Bench::new().await;
    let params =
        json!({ "name": "khoa", "value": "giá-trị-trong-két-9731", "domains": ["127.0.0.1"] });
    bench.call("vault.add", params).await;
    let mut events = bench.app.events();
    let mut doc = request("Dòng", feed.url.clone());
    doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:khoa}}" }]);
    let running = sending(&bench, doc);
    feed.push("data: trả lại giá-trị-trong");
    let (id, _) = received(&mut events, 1).await;
    let early = bench.call("response.tail", next_of(&id)).await;
    feed.push("-két-9731 hết\n\n");
    received(&mut events, 40).await;
    let tail = bench.call("response.tail", next_of(&id)).await;
    let data = event_data(&bench, &id).await;
    for text in [&early["text"], &tail["text"], &json!(data)] {
        let text = text.to_string();
        assert!(
            !text.contains("giá-trị-trong") && !text.contains("9731"),
            "{text}"
        );
    }
    bench.call("request.stop", json!({ "send": "gui" })).await;
    running.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_end_of_the_body_is_told_while_the_script_is_still_working() {
    let mut feed = Feed::start("text/plain");
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let mut doc = request("Dòng", feed.url.clone());
    doc["scripts"] = json!({ "afterResponse":
        "const until = Date.now() + 1500; while (Date.now() < until) {}" });
    let running = sending(&bench, doc);
    feed.push("một");
    feed.close();
    let ended = |event: &AppEvent| matches!(event, AppEvent::Receiving { done: true, .. });
    let AppEvent::Receiving { id, .. } = heard(&mut events, ended).await else {
        unreachable!()
    };
    assert!(!running.is_finished());
    let tail = bench.call("response.tail", next_of(&id)).await;
    assert_eq!(tail["text"], "một");
    running.await.unwrap();
}

/// Holding back until that much text arrived would stall a slow stream behind a long key.
#[tokio::test(flavor = "multi_thread")]
async fn a_long_vault_value_does_not_hold_back_what_cannot_be_part_of_it() {
    let feed = Feed::start("text/event-stream");
    let bench = Bench::new().await;
    let value = "Ab3x".repeat(100);
    let params = json!({ "name": "khoa", "value": value, "domains": ["127.0.0.1"] });
    bench.call("vault.add", params).await;
    let mut events = bench.app.events();
    let mut doc = request("Dòng", feed.url.clone());
    doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:khoa}}" }]);
    let running = sending(&bench, doc);
    feed.push("data: một\n\n");
    let (id, _) = received(&mut events, 1).await;
    assert_eq!(event_data(&bench, &id).await, ["một"]);
    bench.call("request.stop", json!({ "send": "gui" })).await;
    running.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn text_is_read_with_the_charset_the_server_names() {
    let feed = Feed::start("text/plain; charset=windows-1258");
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let running = sending(&bench, request("Dòng", feed.url.clone()));
    feed.push(b"Vi\xea");
    feed.push(b"\xf2t Nam\n");
    let (id, _) = received(&mut events, 9).await;
    let tail = bench.call("response.tail", next_of(&id)).await;
    assert_eq!(tail["text"], "Việt Nam\n");
    bench.call("request.stop", json!({ "send": "gui" })).await;
    running.await.unwrap();
}
