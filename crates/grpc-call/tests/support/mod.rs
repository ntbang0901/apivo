//! Runs one gRPC item through `Runner` and listens to what happens.
#![allow(dead_code)]

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use s1post_grpc::Schema;
use s1post_grpc_call::{GrpcCaller, Schemas};
use s1post_model::{CallDef, Collection, Node};
use s1post_runner::{
    Event, FileAccess, ItemOutcome, Listener, RunOptions, Runner, RunnerConfig,
    call::{Answer, Live, Say, Signal, Viewer},
};
use s1post_testkit::grpc::shop_schema;
use serde_json::{Value, json};
use tokio::{sync::Notify, sync::mpsc::UnboundedSender, task::JoinHandle};

pub struct Shop {
    ready: Option<Arc<Schema>>,
    kept: Mutex<Vec<String>>,
}

impl Shop {
    /// No definitions yet, so the call has to ask the server.
    pub fn empty() -> Self {
        Self {
            ready: None,
            kept: Mutex::default(),
        }
    }

    pub fn ready() -> Self {
        Self {
            ready: Some(Arc::new(shop_schema())),
            ..Self::empty()
        }
    }

    /// The user's definitions, which may not match the server.
    pub fn with(schema: Schema) -> Self {
        Self {
            ready: Some(Arc::new(schema)),
            ..Self::empty()
        }
    }

    pub fn kept(&self) -> Vec<String> {
        self.kept.lock().unwrap().clone()
    }
}

impl Schemas for Shop {
    fn find(&self, _: &str) -> Result<Option<Arc<Schema>>, String> {
        Ok(self.ready.clone())
    }

    fn keep(&self, origin: &str, _: &[Vec<u8>]) {
        self.kept.lock().unwrap().push(origin.to_owned());
    }
}

pub fn config() -> RunnerConfig {
    RunnerConfig::new(FileAccess::new(std::env::temp_dir()))
}

/// Describes one call. Tests add `headers`, `auth`, `options`, `verifyTls`.
pub fn grpc(url: &str, method: &str, messages: &[&str]) -> Value {
    json!({"url": url, "method": method, "messages": messages})
}

fn collection(call: &Value) -> Collection {
    let headers: Vec<Value> = call["headers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|pair| json!({"key": pair[0], "value": pair[1]}))
        .collect();
    let mut item = json!({
        "name": "A",
        "request": {"method": "POST", "url": call["url"], "header": headers},
    });
    if let Some(token) = call["auth"]["token"].as_str() {
        item["request"]["auth"] =
            json!({"type": "bearer", "bearer": [{"key": "token", "value": token}]});
    }
    if call["verifyTls"] == false {
        item["protocolProfileBehavior"] = json!({"strictSSL": false});
    }
    let root = json!({"info": {"name": "C"}, "item": [item]});
    let mut collection = Collection::from_value(&root).unwrap();
    let Node::Item(item) = &mut collection.nodes[0] else {
        panic!("it must be a request");
    };
    let raw = call["messages"].as_array().unwrap();
    item.call = Some(CallDef {
        kind: "grpc".into(),
        doc: json!({"method": call["method"], "options": call["options"].as_object().cloned().unwrap_or_default()}),
        raw: raw
            .iter()
            .map(|text| text.as_str().unwrap().to_owned())
            .collect(),
    });
    collection
}

#[derive(Default)]
struct Ears {
    seen: Mutex<Vec<String>>,
    outcome: Mutex<Option<ItemOutcome>>,
}

impl Listener for Ears {
    fn on(&self, event: &Event) {
        if let Event::ItemFinished(report) = event {
            *self.outcome.lock().unwrap() = Some(report.outcome.clone());
        }
    }
}

impl Live for Ears {
    fn on(&self, signal: Signal<'_>) {
        let line = match signal {
            Signal::Opened { .. } => "opened".to_owned(),
            Signal::Answered { .. } => "answered".to_owned(),
            Signal::Message { outgoing, text, .. } => {
                let way = if outgoing { "out" } else { "in" };
                format!("{way} {text}")
            }
            Signal::Notice(text) => format!("notice {text}"),
        };
        self.seen.lock().unwrap().push(line);
    }
}

pub struct Open {
    ears: Arc<Ears>,
    stop: Arc<Notify>,
    say: UnboundedSender<Say>,
    running: Option<JoinHandle<()>>,
    /// Keeps the connection alive after the call like the real app, so the server sees exactly what the client sent.
    _runner: Arc<Runner>,
}

impl Open {
    pub fn seen(&self) -> Vec<String> {
        self.ears.seen.lock().unwrap().clone()
    }

    pub async fn wait_for(&self, start: &str) {
        for _ in 0..500 {
            if self.seen().iter().any(|line| line.starts_with(start)) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("did not see {start:?} in {:?}", self.seen());
    }

    pub fn say(&self, say: Say) {
        self.say.send(say).unwrap();
    }

    pub fn stop(&self) {
        self.stop.notify_one();
    }

    pub async fn outcome(&mut self) -> ItemOutcome {
        let running = self.running.take().unwrap();
        tokio::time::timeout(Duration::from_secs(20), running)
            .await
            .expect("the call must finish")
            .unwrap();
        self.ears.outcome.lock().unwrap().clone().unwrap()
    }
}

fn launch(config: RunnerConfig, shop: Arc<Shop>, call: Value, watched: bool) -> Open {
    let ears = Arc::new(Ears::default());
    let stop = Arc::new(Notify::new());
    let (viewer, say) = Viewer::new(ears.clone(), stop.clone());
    let mut options = RunOptions {
        callers: vec![Arc::new(GrpcCaller::new(shop))],
        viewer: watched.then_some(viewer),
        ..RunOptions::default()
    };
    options.environment.set("who", json!("an"));
    let listener = ears.clone();
    let runner = Arc::new(Runner::new(config).unwrap());
    let shared = runner.clone();
    let running = tokio::spawn(async move {
        shared
            .run(&collection(&call), options, listener)
            .await
            .unwrap();
    });
    Open {
        ears,
        stop,
        say,
        running: Some(running),
        _runner: runner,
    }
}

/// Calls as when someone is watching.
pub fn start(config: RunnerConfig, shop: Arc<Shop>, call: Value) -> Open {
    launch(config, shop, call, true)
}

/// Calls without a viewer, then waits for the result.
pub async fn go(config: RunnerConfig, shop: Arc<Shop>, call: Value) -> ItemOutcome {
    launch(config, shop, call, false).outcome().await
}

pub fn answer(outcome: &ItemOutcome) -> &Answer {
    let ItemOutcome::Called(answer) = outcome else {
        panic!("the call must work: {outcome:?}");
    };
    answer
}

pub fn view(outcome: &ItemOutcome) -> &Value {
    &answer(outcome).view
}

/// A temporary folder, deleted by itself.
pub struct Gone(pub PathBuf);

impl Gone {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("s1post-grpc-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A proxy that only knows `CONNECT`. Returns the port and the targets tunnelled.
pub fn proxy() -> (u16, Arc<Mutex<Vec<String>>>) {
    listening(false)
}

/// The proxy sends the `CONNECT` answer together with the server's first bytes, as when both happen to arrive in
/// one packet. An HTTP/2 server speaks first as soon as the connection is up.
pub fn eager_proxy() -> (u16, Arc<Mutex<Vec<String>>>) {
    listening(true)
}

fn listening(eager: bool) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let tunnels = Arc::new(Mutex::new(vec![]));
    let seen = tunnels.clone();
    thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let seen = seen.clone();
            thread::spawn(move || tunnel(client, &seen, eager));
        }
    });
    (port, tunnels)
}

fn tunnel(mut client: TcpStream, seen: &Mutex<Vec<String>>, eager: bool) {
    let mut head = vec![];
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") && client.read_exact(&mut byte).is_ok() {
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head);
    let target = head.split(' ').nth(1).unwrap_or_default().to_owned();
    let Ok(mut server) = TcpStream::connect(&target) else {
        return;
    };
    seen.lock().unwrap().push(target);
    let mut answer = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
    if eager {
        let mut first = [0; 1024];
        let Ok(read) = server.read(&mut first) else {
            return;
        };
        answer.extend_from_slice(&first[..read]);
    }
    if client.write_all(&answer).is_err() {
        return;
    }
    let (Ok(mut from), Ok(mut to)) = (client.try_clone(), server.try_clone()) else {
        return;
    };
    thread::spawn(move || {
        let _ = std::io::copy(&mut from, &mut to);
    });
    let _ = std::io::copy(&mut server, &mut client);
}
