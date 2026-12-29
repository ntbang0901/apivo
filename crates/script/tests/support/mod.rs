//! A fake host for tests: records everything the script asks and answers from a given table.
#![allow(dead_code)]

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use apivo_core::{Headers, Scope, Scopes, Variable};
use apivo_script::{
    Context, CookieCall, CookieView, Engine, EngineConfig, Host, HostError, LogLevel, Outcome,
    Phase, ResponseView, RunCall, RunReply, Script, SendReply, TestResult, VaultCall,
};
use async_trait::async_trait;
use bytes::Bytes;
use serde_json::{Value, json};

/// The base of every address that can be answered.
pub const BASE: &str = "http://127.0.0.1:4242";

#[derive(Default)]
pub struct FakeHost {
    pub console: Mutex<Vec<(LogLevel, Vec<Value>)>>,
    pub tests: Mutex<Vec<TestResult>>,
    pub sent: Mutex<Vec<Value>>,
    pub ran: Mutex<Vec<RunCall>>,
    /// Variables the child request changes when it runs.
    pub on_run: Option<fn(&mut Scopes)>,
    pub jar: Mutex<Vec<CookieView>>,
    pub vault: Mutex<HashMap<String, String>>,
    /// By path, without the query.
    pub replies: HashMap<String, ResponseView>,
    /// Makes a new body for each `pm.sendRequest` answer.
    pub make_body: Option<Box<dyn Fn() -> Bytes + Send + Sync>>,
}

impl FakeHost {
    pub fn replying(path: &str, status: u16, body: &str) -> Self {
        let response = ResponseView {
            status,
            ..response(body)
        };
        Self {
            replies: HashMap::from([(path.into(), response)]),
            ..Self::default()
        }
    }

    /// The console lines as `[level, values...]`.
    pub fn lines(&self) -> Vec<Value> {
        let console = self.console.lock().unwrap();
        let line = |(level, values): &(LogLevel, Vec<Value>)| {
            let mut line = vec![json!(level_name(*level))];
            line.extend(values.iter().cloned());
            Value::Array(line)
        };
        console.iter().map(line).collect()
    }

    /// Every printed value joined into text. Handy for tests that only print text.
    pub fn printed(&self) -> String {
        let text = |value: &Value| value.as_str().map_or(value.to_string(), String::from);
        let console = self.console.lock().unwrap();
        let lines: Vec<String> = console
            .iter()
            .map(|(_, values)| values.iter().map(text).collect::<Vec<_>>().join(" "))
            .collect();
        lines.join("\n")
    }
}

pub fn level_name(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Log => "log",
        LogLevel::Info => "info",
        LogLevel::Warn => "warn",
        LogLevel::Error => "error",
        LogLevel::Debug => "debug",
    }
}

#[async_trait]
impl Host for FakeHost {
    fn console(&self, level: LogLevel, values: Vec<Value>) {
        self.console.lock().unwrap().push((level, values));
    }

    fn console_clear(&self) {
        self.console.lock().unwrap().clear();
    }

    fn test(&self, result: &TestResult) {
        self.tests.lock().unwrap().push(result.clone());
    }

    async fn send_request(&self, request: Value) -> Result<SendReply, HostError> {
        let url = request["url"]["raw"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        self.sent.lock().unwrap().push(request);
        let path = url.strip_prefix(BASE).ok_or_else(|| HostError {
            code: Some("ECONNREFUSED".into()),
            message: "connect ECONNREFUSED 127.0.0.1:1".into(),
            ..HostError::default()
        })?;
        let path = path.split('?').next().unwrap_or_default();
        let mut response = self
            .replies
            .get(path)
            .cloned()
            .unwrap_or_else(|| ResponseView {
                status: 404,
                reason: "Not Found".into(),
                ..response("")
            });
        if let Some(make_body) = &self.make_body {
            response.body = make_body();
        }
        let mut jar = self.jar.lock().unwrap();
        for header in response.headers.iter() {
            if header.name.eq_ignore_ascii_case("set-cookie") {
                jar.push(parse_cookie(&header.value));
            }
        }
        Ok(SendReply {
            response,
            cookies: jar.clone(),
        })
    }

    async fn run_request(&self, call: RunCall) -> RunReply {
        let mut scopes = call.scopes.clone();
        if let Some(change) = self.on_run {
            change(&mut scopes);
        }
        let reply = self.replies.get(&call.name_or_id).cloned();
        let reply = if call.name_or_id == "hỏng" {
            Err(HostError {
                code: Some("ECONNREFUSED".into()),
                message: "could not connect".into(),
                ..HostError::default()
            })
        } else {
            Ok(reply.map(|response| SendReply {
                response,
                cookies: vec![],
            }))
        };
        self.ran.lock().unwrap().push(call);
        RunReply { reply, scopes }
    }

    async fn cookies(&self, call: CookieCall) -> Result<Vec<CookieView>, HostError> {
        let mut jar = self.jar.lock().unwrap();
        Ok(match call {
            CookieCall::Get { name, .. } => jar
                .iter()
                .filter(|cookie| cookie.name == name)
                .cloned()
                .collect(),
            CookieCall::All { .. } => jar.clone(),
            CookieCall::Set { mut cookie, .. } => {
                if cookie.domain.is_empty() {
                    cookie.domain = "127.0.0.1".into();
                    cookie.host_only = true;
                }
                if cookie.path.is_empty() {
                    cookie.path = "/".into();
                }
                jar.retain(|known| known.name != cookie.name);
                jar.push(cookie.clone());
                vec![cookie]
            }
            CookieCall::Unset { name, .. } => {
                jar.retain(|cookie| cookie.name != name);
                vec![]
            }
            CookieCall::Clear { .. } => {
                jar.clear();
                vec![]
            }
        })
    }

    async fn vault(&self, call: VaultCall) -> Result<Option<String>, HostError> {
        let mut vault = self.vault.lock().unwrap();
        match call {
            VaultCall::Get { key } if key == "denied" => Err(HostError {
                code: None,
                message: "Vault access denied".into(),
                ..HostError::default()
            }),
            VaultCall::Get { key } => Ok(vault.get(&key).cloned()),
            VaultCall::Set { key, value } => {
                vault.insert(key, value);
                Ok(None)
            }
            VaultCall::Unset { key } => {
                vault.remove(&key);
                Ok(None)
            }
        }
    }
}

fn parse_cookie(text: &str) -> CookieView {
    let mut parts = text.split(';').map(str::trim);
    let (name, value) = parts.next().and_then(|pair| pair.split_once('=')).unwrap();
    CookieView {
        name: name.into(),
        value: value.into(),
        domain: "127.0.0.1".into(),
        host_only: true,
        path: "/".into(),
        http_only: parts.any(|part| part.eq_ignore_ascii_case("httponly")),
        ..CookieView::default()
    }
}

pub fn response(body: &str) -> ResponseView {
    let mut headers = Headers::new();
    headers.push("Content-Type", "application/json");
    ResponseView {
        status: 200,
        reason: "OK".into(),
        headers,
        body: body.to_owned().into(),
        time_ms: 12,
        size: body.len() as u64,
    }
}

pub fn scope(values: &[(&str, Value)]) -> Scope {
    Scope {
        values: values
            .iter()
            .map(|(key, value)| Variable::new(*key, value.clone()))
            .collect(),
        ..Scope::default()
    }
}

/// A script running after the response, named "Đăng nhập".
pub fn script(source: &str) -> Script {
    Script {
        phase: Phase::Test,
        source: source.into(),
        name: "Đăng nhập".into(),
        context: Context {
            request_id: "r1".into(),
            request_name: "req".into(),
            iteration: 0,
            iteration_count: 1,
            location: vec!["c".into(), "req".into()],
            owner: "req".into(),
            scopes: Scopes::default(),
            request: json!({ "method": "GET", "url": format!("{BASE}/x") }),
            response: Some(response(r#"{"ok":true}"#)),
            cookies: vec![],
            veil: None,
        },
        timeout: Some(Duration::from_secs(20)),
    }
}

pub fn before_request(source: &str) -> Script {
    let mut script = script(source);
    script.phase = Phase::PreRequest;
    script.context.response = None;
    script
}

pub fn engine() -> Engine {
    Engine::new(EngineConfig::default()).unwrap()
}

pub async fn run(source: &str) -> (Outcome, Arc<FakeHost>) {
    run_with(script(source), FakeHost::default()).await
}

pub async fn run_with(script: Script, host: FakeHost) -> (Outcome, Arc<FakeHost>) {
    let host = Arc::new(host);
    let outcome = engine()
        .run(script, Arc::clone(&host) as Arc<dyn Host>)
        .await;
    (outcome, host)
}

/// The script's error message, empty when there is none.
pub fn error_of(outcome: &Outcome) -> String {
    outcome
        .error
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default()
}
