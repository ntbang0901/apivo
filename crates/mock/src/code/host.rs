//! The Rust side of running code: hands it requests and does what it asks for.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use async_trait::async_trait;
use bytes::Bytes;
use s1post_runner::Datasets;
use s1post_script::{
    CookieCall, CookieView, DatasetCall, Host, HostError, LogLevel, RunCall, RunReply, SendReply,
    TestResult, TestStatus, VaultCall,
};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot, watch};

use super::{Current, State, files};
use crate::{
    answer::{Incoming, Reply, ReplyBody, Why, from_example},
    examples::{body::pairs, example, paths},
    log::{CallKind, ExampleRef},
    record::Recorder,
    stream::{Refused, Sending, stream},
    template::Template,
};

/// Long results the code did not read to the end stay on disk. A mock runs all day, so only this many are kept.
const OPEN_RESULTS: usize = 32;

pub(super) enum Delivery {
    Call {
        value: Value,
        body: Option<Bytes>,
    },
    /// Lets the request loop take one turn, which reveals code that is stuck.
    Ping,
}

/// A call waiting for the code to answer.
pub(super) struct Pending {
    pub call: Arc<Incoming>,
    pub sender: Option<oneshot::Sender<Reply>>,
    stream: Option<Sending>,
}

impl Pending {
    pub fn new(call: Arc<Incoming>, sender: oneshot::Sender<Reply>) -> Self {
        Self {
            call,
            sender: Some(sender),
            stream: None,
        }
    }

    /// The caller has left, so nobody receives the answer.
    pub fn is_abandoned(&self) -> bool {
        match &self.sender {
            Some(sender) => sender.is_closed(),
            None => self.stream.as_ref().is_none_or(Sending::is_closed),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pulse {
    /// Since the code took a job and has not come back for the next one.
    pub busy_since: Option<Instant>,
    pub delivered: Instant,
}

pub(super) struct RunHost {
    pub current: Current,
    pub scenario: String,
    pub state: Arc<State>,
    pub recorder: Recorder,
    pub datasets: Option<Arc<dyn Datasets>>,
    /// Results still open, oldest first.
    pub cursors: Mutex<VecDeque<u32>>,
    pub deliveries: tokio::sync::Mutex<mpsc::UnboundedReceiver<Delivery>>,
    pub pending: Mutex<HashMap<u64, Pending>>,
    pub pulse: Mutex<Pulse>,
    /// The call the running code handles, so console lines are attached to it.
    pub call: Mutex<Option<u64>>,
    pub ready: watch::Sender<bool>,
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn refuse(message: impl Into<String>) -> HostError {
    HostError {
        message: message.into(),
        ..HostError::default()
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn header_list(value: &Value) -> Vec<(String, String)> {
    let pairs = value.as_array().into_iter().flatten();
    pairs
        .map(|pair| {
            let part = |at: usize| pair[at].as_str().unwrap_or_default().to_owned();
            (part(0), part(1))
        })
        .collect()
}

impl RunHost {
    fn row(&self, method: &str, path: &str, note: &str, call: Option<u64>, kind: CallKind) {
        self.recorder
            .row(kind, &self.scenario, method, path, note, call);
    }

    fn respond(&self, operation: &Value, bytes: Option<Bytes>) -> Value {
        let closed = || json!({ "closed": true });
        let Some(id) = operation["id"].as_u64() else {
            return closed();
        };
        let mut pending = lock(&self.pending);
        let Some(one) = pending.get_mut(&id) else {
            return closed();
        };
        let mut chunk = operation["text"]
            .as_str()
            .map(|text| Bytes::from(text.to_owned()))
            .unwrap_or_default();
        if let Some(bytes) = bytes {
            chunk = bytes;
        }
        let is_end = operation["end"] == json!(true);
        let failed = operation.get("error").map(|error| {
            let at = text(error, "at");
            let place = if at.is_empty() {
                String::new()
            } else {
                format!(" at {at}")
            };
            format!("the code threw an error{place}: {}", text(error, "message"))
        });
        let mut is_closed = false;
        if let Some(head) = operation.get("head")
            && let Some(sender) = one.sender.take()
        {
            let body = if is_end {
                ReplyBody::Whole(std::mem::take(&mut chunk))
            } else {
                let (sending, parts) = stream();
                one.stream = Some(sending);
                ReplyBody::Stream(parts)
            };
            let status = head["status"].as_u64().unwrap_or(200);
            let reply = Reply {
                status: u16::try_from(status).unwrap_or(500),
                headers: header_list(&head["headers"]),
                body,
                delay: std::time::Duration::ZERO,
                why: Why {
                    note: failed,
                    ..Why::default()
                },
            };
            is_closed = sender.send(reply).is_err();
        }
        if !chunk.is_empty()
            && let Some(sending) = &one.stream
        {
            let sent = sending.send(chunk);
            is_closed = sent.is_err();
            if matches!(sent, Err(Refused::TooSlow)) {
                let note = "the answer was cut because the caller reads too slowly";
                self.row("error", "", note, Some(id), CallKind::Script);
            }
        }
        if is_end || is_closed {
            pending.remove(&id);
        }
        json!({ "closed": is_closed })
    }

    fn state(&self, operation: &Value) -> Result<Value, HostError> {
        let session = text(operation, "session");
        let method = text(operation, "method");
        let key = operation["key"].as_str();
        let value = operation.get("value").cloned();
        let answer = self
            .state
            .apply(session, method, key, value)
            .map_err(refuse)?;
        if !["get", "has", "keys", "size", "toObject"].contains(&method) {
            let call = operation["id"].as_u64();
            let note = operation.get("value").map_or_else(String::new, |value| {
                value.to_string().chars().take(200).collect()
            });
            self.row(
                method,
                key.unwrap_or_default(),
                &note,
                call,
                CallKind::State,
            );
        }
        Ok(answer.map_or_else(|| json!({}), |value| json!({ "value": value })))
    }

    fn matches(&self, operation: &Value) -> Result<Value, HostError> {
        let request = &operation["request"];
        let url = text(request, "url");
        let (path, query) = match url.split_once('?') {
            Some((path, query)) => (path, Some(query.to_owned())),
            None => (url, None),
        };
        let call = Incoming {
            method: text(request, "method").to_owned(),
            path: path.to_owned(),
            query,
            headers: vec![],
            body: Bytes::from(text(request, "body").to_owned()),
        };
        let plan = self.current.get();
        let matched = plan
            .refs
            .matches(text(operation, "ref"), &call, &plan.variables)
            .map_err(refuse)?;
        Ok(json!({ "matched": matched }))
    }

    fn example(&self, operation: &Value) -> Result<Value, HostError> {
        let plan = self.current.get();
        let (request_id, request, saved) =
            plan.refs.example(text(operation, "ref")).map_err(refuse)?;
        let own = super::matching::saved_request(request);
        let asked = saved.request.as_ref().unwrap_or(&own);
        let built = example(saved, asked, &plan.variables);
        let id = operation["id"].as_u64().unwrap_or_default();
        let mut pending = lock(&self.pending);
        let Some(mut one) = pending.remove(&id) else {
            return Ok(json!({}));
        };
        let called = crate::examples::path::Called::new(&one.call.path);
        let captured = paths(asked, &plan.variables)
            .iter()
            .find_map(|path| path.fit(&called, false).ok())
            .map(|fit| fit.captured)
            .unwrap_or_default();
        let template = Template {
            call: &one.call,
            captured: &captured,
            variables: &plan.variables,
            notes: std::cell::RefCell::default(),
        };
        let mut reply = from_example(&built, &one.call, &template);
        reply.why.example = Some(ExampleRef {
            request: request_id.to_owned(),
            example: saved.id.clone(),
            name: if saved.name.is_empty() {
                request.name.clone()
            } else {
                saved.name.clone()
            },
        });
        reply.why.notes.extend(template.notes.into_inner());
        // Headers set by the code replace the example's headers of the same name.
        let own_headers = header_list(&operation["headers"]);
        reply.headers.retain(|(name, _)| {
            !own_headers
                .iter()
                .any(|(other, _)| other.eq_ignore_ascii_case(name))
        });
        reply.headers.extend(own_headers);
        if let Some(sender) = one.sender.take() {
            let _ = sender.send(reply);
        }
        Ok(json!({}))
    }
}

/// The request as the code sees it.
pub(super) fn describe(id: u64, session: &str, call: &Incoming, too_large: bool) -> Value {
    let url = match &call.query {
        Some(query) => format!("{}?{query}", call.path),
        None => call.path.clone(),
    };
    let mut query = serde_json::Map::new();
    for (name, value) in call.query.as_deref().map(pairs).unwrap_or_default() {
        match query.get_mut(&name) {
            None => {
                query.insert(name, Value::String(value));
            }
            Some(Value::Array(list)) => list.push(Value::String(value)),
            Some(first) => *first = json!([first.take(), value]),
        }
    }
    json!({
        "id": id,
        "session": session,
        "method": call.method,
        "url": url,
        "headers": call.headers,
        "query": query,
        "tooLarge": too_large,
    })
}

#[async_trait]
impl Host for RunHost {
    fn console(&self, level: LogLevel, values: Vec<Value>) {
        let level = match level {
            LogLevel::Log => "log",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
            LogLevel::Debug => "debug",
        };
        let words: Vec<String> = values
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned)
            })
            .collect();
        let call = *lock(&self.call);
        self.row(level, "", &words.join(" "), call, CallKind::Script);
    }

    fn test(&self, result: &TestResult) {
        let note = match &result.status {
            TestStatus::Failed(error) => format!("test failed: {}: {}", result.name, error.message),
            TestStatus::Passed => format!("test passed: {}", result.name),
            TestStatus::Skipped => format!("test skipped: {}", result.name),
        };
        let call = *lock(&self.call);
        self.row("test", "", &note, call, CallKind::Script);
    }

    async fn send_request(&self, _request: Value) -> Result<SendReply, HostError> {
        Err(refuse("a mock does not send requests"))
    }

    async fn run_request(&self, call: RunCall) -> RunReply {
        RunReply {
            reply: Err(refuse("a mock does not run requests")),
            scopes: call.scopes,
        }
    }

    async fn cookies(&self, _call: CookieCall) -> Result<Vec<CookieView>, HostError> {
        Err(refuse("a mock has no cookies"))
    }

    async fn vault(&self, _call: VaultCall) -> Result<Option<String>, HostError> {
        Err(refuse("a mock cannot read secrets"))
    }

    async fn dataset(&self, call: DatasetCall) -> Result<Value, HostError> {
        let Some(datasets) = &self.datasets else {
            return Err(refuse("there are no datasets here for pm.datasets"));
        };
        match call {
            DatasetCall::Open(query) => {
                let asking = *lock(&self.call);
                let opened = datasets.open(*query).await;
                let note = match &opened.result {
                    Ok(cursor) if cursor.rows == 1 => format!("1 row: {}", opened.sql),
                    Ok(cursor) => format!("{} rows: {}", cursor.rows, opened.sql),
                    Err(error) => error.clone(),
                };
                self.row("dataset", &opened.dataset, &note, asking, CallKind::Script);
                let cursor = opened.result.map_err(refuse)?;
                if !cursor.first.done {
                    let mut open = lock(&self.cursors);
                    open.push_back(cursor.id);
                    if open.len() > OPEN_RESULTS
                        && let Some(oldest) = open.pop_front()
                    {
                        datasets.close(oldest);
                    }
                }
                Ok(json!({
                    "cursor": cursor.id,
                    "columns": cursor.columns,
                    "rows": cursor.first.rows,
                    "done": cursor.first.done,
                }))
            }
            DatasetCall::Next { cursor } => {
                let batch = datasets.next(cursor).await.map_err(refuse)?;
                if batch.done {
                    lock(&self.cursors).retain(|one| *one != cursor);
                }
                Ok(json!({ "rows": batch.rows, "done": batch.done }))
            }
            DatasetCall::Close { cursor } => {
                lock(&self.cursors).retain(|one| *one != cursor);
                datasets.close(cursor);
                Ok(Value::Null)
            }
        }
    }

    async fn mock_wait(&self) -> Result<(Value, Option<Bytes>), HostError> {
        lock(&self.pulse).busy_since = None;
        self.ready.send_replace(true);
        let next = self.deliveries.lock().await.recv().await;
        let Some(next) = next else {
            return std::future::pending().await;
        };
        let now = Instant::now();
        *lock(&self.pulse) = Pulse {
            busy_since: Some(now),
            delivered: now,
        };
        Ok(match next {
            Delivery::Call { value, body } => (value, body),
            Delivery::Ping => (json!({ "ping": true }), None),
        })
    }

    fn mock(&self, operation: Value, bytes: Option<Bytes>) -> Result<Value, HostError> {
        match text(&operation, "op") {
            "current" => {
                *lock(&self.call) = operation["id"].as_u64();
                Ok(json!({}))
            }
            "respond" => Ok(self.respond(&operation, bytes)),
            "require" => {
                let home = &self.current.get().home;
                files::require(home, text(&operation, "from"), text(&operation, "name"))
                    .map_err(refuse)
            }
            "state" => self.state(&operation),
            "match" => self.matches(&operation),
            "example" => self.example(&operation),
            other => Err(refuse(format!("a mock has no operation {other}"))),
        }
    }
}
