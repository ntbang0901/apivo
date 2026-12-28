//! A viewer watching the response arrive: headers and body pieces before it completes, and when it is
//! cut short what arrived is still the result.

mod support;

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use bytes::Bytes;
use s1post_http::{Halt, HttpError};
use s1post_runner::{Event, Follower, Head, ItemOutcome, Listener, Runner, RunnerConfig};
use s1post_testkit::Server;
use serde_json::{Value, json};
use support::{after, collection, config, options, scripted};

/// Sends headers and one chunk, then goes quiet (`hangs`) or drops the connection.
fn streaming(chunk: &'static str, hangs: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
            let body = format!("{head}{:x}\r\n{chunk}\r\n", chunk.len());
            stream.write_all(body.as_bytes()).unwrap();
            if hangs {
                thread::sleep(Duration::from_secs(60));
            }
        }
    });
    format!("http://{address}")
}

#[derive(Default)]
struct Watched {
    halt: Arc<Halt>,
    stop_at_first_chunk: bool,
    seen: Mutex<Vec<String>>,
}

impl Follower for Watched {
    fn halt(&self) -> Arc<Halt> {
        self.halt.clone()
    }

    fn head(&self, head: Head) {
        self.seen
            .lock()
            .unwrap()
            .push(format!("head {}", head.status));
    }

    fn chunk(&self, chunk: Bytes) {
        let text = String::from_utf8_lossy(&chunk).into_owned();
        self.seen.lock().unwrap().push(text);
        if self.stop_at_first_chunk {
            self.halt.stop();
        }
    }

    fn cut(&self, error: &HttpError) {
        let mark = match error {
            HttpError::Stopped => "stopped",
            HttpError::Closed => "closed",
            HttpError::BodyTooLarge { .. } => "too large",
            _ => "other",
        };
        self.seen.lock().unwrap().push(mark.into());
    }

    fn done(&self) {
        self.seen.lock().unwrap().push("done".into());
    }
}

struct Watching {
    follower: Arc<Watched>,
    events: Mutex<Vec<Event>>,
}

impl Listener for Watching {
    fn on(&self, event: &Event) {
        self.events.lock().unwrap().push(event.clone());
    }

    fn follower(&self) -> Option<Arc<dyn Follower>> {
        Some(self.follower.clone())
    }
}

/// Runs a request with a test; returns what the viewer saw and the events.
async fn watch(
    base: &str,
    path: &str,
    follower: Watched,
    config: RunnerConfig,
) -> (Vec<String>, Vec<Event>) {
    let test =
        after("pm.test('thấy', () => pm.expect(pm.response.text()).to.include('data: một'));");
    let items = [scripted("A", path, &[test])];
    let mut options = options(&Server::start());
    options.environment = [("base", base)].into_iter().collect();
    let listener = Arc::new(Watching {
        follower: Arc::new(follower),
        events: Mutex::default(),
    });
    let collection = s1post_model::Collection::from_value(&collection(&items)).unwrap();
    Runner::new(config)
        .unwrap()
        .run(&collection, options, listener.clone())
        .await
        .unwrap();
    let seen = listener.follower.seen.lock().unwrap().clone();
    let events = listener.events.lock().unwrap().clone();
    (seen, events)
}

fn outcome(events: &[Event]) -> (String, Vec<Value>) {
    let report = events
        .iter()
        .find_map(|event| match event {
            Event::ItemFinished(report) => Some(report),
            _ => None,
        })
        .unwrap();
    let body = match &report.outcome {
        ItemOutcome::Answered(exchange) => {
            String::from_utf8_lossy(&exchange.response().body).into_owned()
        }
        other => format!("{other:?}"),
    };
    let tests = report
        .tests
        .iter()
        .map(|test| {
            json!(matches!(
                test.result.status,
                s1post_script::TestStatus::Passed
            ))
        })
        .collect();
    (body, tests)
}

#[tokio::test]
async fn stopping_keeps_the_part_received_and_runs_the_test_script_on_it() {
    let base = streaming("data: một\n\n", true);
    let follower = Watched {
        stop_at_first_chunk: true,
        ..Watched::default()
    };
    let (seen, events) = watch(&base, "/", follower, config()).await;
    assert_eq!(seen, ["head 200", "data: một\n\n", "stopped", "done"]);
    let (body, tests) = outcome(&events);
    assert_eq!(body, "data: một\n\n");
    assert_eq!(tests, [json!(true)]);
}

#[tokio::test]
async fn a_broken_connection_keeps_the_part_received() {
    let base = streaming("data: một\n\n", false);
    let (seen, events) = watch(&base, "/", Watched::default(), config()).await;
    assert_eq!(seen, ["head 200", "data: một\n\n", "closed", "done"]);
    assert_eq!(outcome(&events).0, "data: một\n\n");
}

#[tokio::test]
async fn the_size_limit_stops_and_keeps_what_fitted() {
    let server = Server::with_replies(&json!({"/big": {"body": "data: một".repeat(1000)}}));
    let config = RunnerConfig {
        max_body: Some(64),
        ..config()
    };
    let (seen, events) = watch(&server.url(""), "/big", Watched::default(), config).await;
    assert_eq!(seen[seen.len() - 2..], ["too large", "done"]);
    assert!(outcome(&events).0.len() <= 64);
}

#[tokio::test]
async fn only_the_final_response_of_a_redirect_is_shown() {
    let server = Server::with_replies(&json!({
        "/from": {"status": 302, "headers": [["Location", "/to"]], "body": "đi chỗ khác"},
        "/to": {"body": "data: một"},
    }));
    let (seen, _) = watch(&server.url(""), "/from", Watched::default(), config()).await;
    assert_eq!(seen, ["head 200", "data: một", "done"]);
}
