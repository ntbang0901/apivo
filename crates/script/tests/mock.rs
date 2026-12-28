//! Mock code runs forever in one script: it takes each request from the host and answers through the host.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use bytes::Bytes;
use s1post_script::{
    CookieCall, CookieView, Engine, EngineConfig, Host, HostError, LogLevel, Outcome, Phase,
    RunCall, RunReply, SendReply, VaultCall,
};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

mod support;

#[derive(Clone, Debug)]
struct Answer {
    status: u64,
    headers: Value,
    body: Vec<u8>,
    error: Value,
}

struct Waiting {
    head: Option<(u64, Value)>,
    body: Vec<u8>,
    done: oneshot::Sender<Answer>,
}

type Call = (Value, Option<Bytes>);

#[derive(Default)]
struct MockHost {
    calls: Option<tokio::sync::Mutex<mpsc::Receiver<Call>>>,
    waiting: Mutex<HashMap<u64, Waiting>>,
    files: HashMap<&'static str, &'static str>,
    state: Mutex<HashMap<String, Value>>,
    lines: Mutex<Vec<String>>,
}

#[async_trait]
impl Host for MockHost {
    fn console(&self, _level: LogLevel, values: Vec<Value>) {
        let line: Vec<String> = values
            .iter()
            .map(|value| value.as_str().map_or(value.to_string(), String::from))
            .collect();
        self.lines.lock().unwrap().push(line.join(" "));
    }

    async fn send_request(&self, _request: Value) -> Result<SendReply, HostError> {
        unreachable!("a mock does not send requests")
    }

    async fn run_request(&self, _call: RunCall) -> RunReply {
        unreachable!("a mock does not run requests")
    }

    async fn cookies(&self, _call: CookieCall) -> Result<Vec<CookieView>, HostError> {
        unreachable!("a mock does not read cookies")
    }

    async fn vault(&self, _call: VaultCall) -> Result<Option<String>, HostError> {
        unreachable!("a mock does not read the vault")
    }

    async fn mock_wait(&self) -> Result<(Value, Option<Bytes>), HostError> {
        match self.calls.as_ref().unwrap().lock().await.recv().await {
            Some(call) => Ok(call),
            None => std::future::pending().await,
        }
    }

    fn mock(&self, operation: Value, bytes: Option<Bytes>) -> Result<Value, HostError> {
        let refuse = |message: &str| HostError {
            message: message.into(),
            ..HostError::default()
        };
        Ok(match operation["op"].as_str().unwrap_or_default() {
            "respond" => {
                let id = operation["id"].as_u64().unwrap();
                let mut all = self.waiting.lock().unwrap();
                let waiting = all.get_mut(&id).ok_or_else(|| refuse("unknown"))?;
                if let Some(head) = operation.get("head") {
                    waiting.head =
                        Some((head["status"].as_u64().unwrap(), head["headers"].clone()));
                }
                if let Some(text) = operation["text"].as_str() {
                    waiting.body.extend_from_slice(text.as_bytes());
                }
                waiting.body.extend(bytes.unwrap_or_default());
                if operation["end"] == json!(true) {
                    let waiting = all.remove(&id).unwrap();
                    let (status, headers) = waiting.head.unwrap();
                    let _ = waiting.done.send(Answer {
                        status,
                        headers,
                        body: waiting.body,
                        error: operation["error"].clone(),
                    });
                }
                json!({ "closed": false })
            }
            "require" => {
                let name = operation["name"].as_str().unwrap().trim_start_matches("./");
                let code = self
                    .files
                    .get(name)
                    .ok_or_else(|| refuse("there is no such file"))?;
                if name.ends_with(".json") {
                    json!({ "path": name, "value": serde_json::from_str::<Value>(code).unwrap() })
                } else {
                    json!({ "path": name, "code": code })
                }
            }
            "state" => {
                let mut state = self.state.lock().unwrap();
                let key = operation["key"].as_str().unwrap_or_default().to_owned();
                match operation["method"].as_str().unwrap() {
                    "get" => state
                        .get(&key)
                        .map_or(json!({}), |value| json!({ "value": value })),
                    "set" => {
                        state.insert(key, operation["value"].clone());
                        json!({})
                    }
                    "increment" => {
                        let next = state.get(&key).and_then(Value::as_f64).unwrap_or_default()
                            + operation["value"].as_f64().unwrap();
                        state.insert(key, json!(next));
                        json!({ "value": next })
                    }
                    _ => return Err(refuse("unknown command")),
                }
            }
            "match" => json!({ "matched": operation["request"]["method"] == json!("GET") }),
            _ => json!({}),
        })
    }
}

struct Served {
    send: mpsc::Sender<(Value, Option<Bytes>)>,
    host: Arc<MockHost>,
    run: tokio::task::JoinHandle<Outcome>,
    next: u64,
}

impl Served {
    fn new(code: &str, files: &[(&'static str, &'static str)]) -> Self {
        let (send, receive) = mpsc::channel(64);
        let host = Arc::new(MockHost {
            calls: Some(tokio::sync::Mutex::new(receive)),
            files: files.iter().copied().collect(),
            ..MockHost::default()
        });
        let mut script = support::script(code);
        script.phase = Phase::Mock;
        script.name = "default.js".into();
        script.timeout = None;
        script.context.response = None;
        script.context.request = json!({ "port": 4500 });
        script.context.scopes.environment = support::scope(&[("base", json!("http://x"))]);
        let engine = Engine::new(EngineConfig {
            extensions: vec![s1post_webapi::install],
            ..EngineConfig::default()
        })
        .unwrap();
        let shared = Arc::clone(&host) as Arc<dyn Host>;
        let run = tokio::spawn(async move {
            let environment = engine.environment();
            environment.run(script, shared).await
        });
        Self {
            send,
            host,
            run,
            next: 0,
        }
    }

    async fn call(&mut self, method: &str, url: &str, body: &str) -> Answer {
        self.next += 1;
        let (done, answer) = oneshot::channel();
        self.host.waiting.lock().unwrap().insert(
            self.next,
            Waiting {
                head: None,
                body: vec![],
                done,
            },
        );
        let call = json!({
            "id": self.next,
            "method": method,
            "url": url,
            "headers": [["Content-Type", "application/json"], ["X-Một", "a"]],
            "query": { "q": "1" },
            "tooLarge": false,
        });
        let body = (!body.is_empty()).then(|| Bytes::from(body.to_owned()));
        self.send.send((call, body)).await.unwrap();
        tokio::time::timeout(Duration::from_secs(10), answer)
            .await
            .unwrap_or_else(|_| panic!("no answer seen: {:?}", self.host.lines.lock().unwrap()))
            .unwrap()
    }

    fn lines(&self) -> Vec<String> {
        self.host.lines.lock().unwrap().clone()
    }
}

fn text(answer: &Answer) -> &str {
    std::str::from_utf8(&answer.body).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_style_server_reads_the_request_and_answers() {
    let mut served = Served::new(
        "const http = require('node:http');
         let count = 0;
         http.createServer((req, res) => {
           count += 1;
           res.writeHead(201, { 'X-Lan': String(count), 'Set-Cookie': ['a=1', 'b=2'] });
           res.write(req.method + ' ' + req.url + ' ');
           res.end(JSON.stringify([req.body, req.query, req.headers['x-một'], process.env.PORT]));
         }).listen(process.env.PORT);",
        &[],
    );
    let answer = served.call("POST", "/a?q=1", r#"{"n":2}"#).await;
    assert_eq!(answer.status, 201);
    assert_eq!(
        answer.headers,
        json!([["X-Lan", "1"], ["Set-Cookie", "a=1"], ["Set-Cookie", "b=2"]])
    );
    assert_eq!(
        text(&answer),
        r#"POST /a?q=1 [{"n":2},{"q":"1"},"a","4500"]"#
    );
    let again = served.call("GET", "/a", "").await;
    assert_eq!(again.headers[0], json!(["X-Lan", "2"]));
    assert_eq!(text(&again), r#"GET /a [null,{"q":"1"},"a","4500"]"#);
    served.run.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exported_function_may_return_the_answer() {
    let mut served = Served::new(
        "module.exports = async (req) => {
           let chunks = '';
           for await (const chunk of req) chunks += chunk;
           await new Promise((done) => setTimeout(done, 5));
           return { status: 202, headers: { 'X-A': '1' }, body: { got: chunks, base: pm.environment.get('base') } };
         };",
        &[],
    );
    let answer = served.call("POST", "/", "xin chào").await;
    assert_eq!(answer.status, 202);
    assert_eq!(
        answer.headers,
        json!([["X-A", "1"], ["Content-Type", "application/json"]])
    );
    assert_eq!(text(&answer), r#"{"got":"xin chào","base":"http://x"}"#);
    served.run.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn state_survives_between_calls_and_events_work() {
    let mut served = Served::new(
        "require('http').createServer((req, res) => {
           let data = '';
           req.on('data', (chunk) => { data += chunk; });
           req.on('end', async () => {
             await pm.state.set('last', data);
             const n = await pm.state.increment('count');
             res.end(`${n} ${await pm.state.get('last')} ${await pm.state.get('none')}`);
           });
         });",
        &[],
    );
    assert_eq!(
        text(&served.call("POST", "/", "một").await),
        "1 một undefined"
    );
    assert_eq!(
        text(&served.call("POST", "/", "hai").await),
        "2 hai undefined"
    );
    served.run.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn files_beside_the_mock_are_required_and_errors_point_at_their_line() {
    let mut served = Served::new(
        "const lib = require('./lib/rest.js');
         const rows = require('./data/items.json');
         module.exports = (req, res) => {
           if (req.url === '/boom') lib.boom();
           res.end(lib.join(rows));
         };",
        &[
            (
                "lib/rest.js",
                "exports.join = (rows) => rows.join('-');\nexports.boom = () => {\n  null.x;\n};",
            ),
            ("data/items.json", "[1,2]"),
        ],
    );
    assert_eq!(text(&served.call("GET", "/", "").await), "1-2");
    let failed = served.call("GET", "/boom", "").await;
    assert_eq!(failed.status, 500);
    let body: Value = serde_json::from_slice(&failed.body).unwrap();
    assert_eq!(body["error"]["name"], "mockScriptError");
    assert_eq!(body["error"]["at"], "lib/rest.js:3:3");
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("TypeError: "),
        "{body}"
    );
    assert_eq!(failed.error["at"], "lib/rest.js:3:3");
    // An error in one request does not break the next ones.
    assert_eq!(served.call("GET", "/", "").await.status, 200);
    served.run.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sandbox_refuses_files_network_and_secrets() {
    let mut served = Served::new(
        "module.exports = async (req, res) => {
           const out = [];
           for (const name of ['fs', 'node:child_process', 'net', 'https']) {
             try { require(name); out.push('mở được ' + name); } catch (error) { out.push(error.message); }
           }
           for (const use of [() => pm.sendRequest, () => pm.vault, () => pm.cookies, () => pm.environment.set('a', 1), () => res.json]) {
             try { use(); out.push('dùng được'); } catch (error) { out.push(error.message); }
           }
           pm.test('còn lại', () => pm.expect(require('lodash').last(out)).to.be.a('string'));
           console.log(pm.mock.matchRequest('a/b', req), typeof fetch);
           res.end(out.join('\\n'));
         };",
        &[],
    );
    let answer = served.call("GET", "/", "").await;
    let lines: Vec<&str> = text(&answer).split('\n').collect();
    assert_eq!(lines.len(), 9, "{lines:?}");
    assert!(
        lines[..4].iter().all(|line| line.contains("sandbox")),
        "{lines:?}"
    );
    assert!(
        lines[4..7]
            .iter()
            .all(|line| line.contains("is not in the mock")),
        "{lines:?}"
    );
    assert!(lines[7].contains("read-only"), "{lines:?}");
    assert!(lines[8].contains("res.json()"), "{lines:?}");
    assert_eq!(served.lines(), ["true undefined"]);
    served.run.abort();
}

#[tokio::test]
async fn code_that_never_serves_or_does_not_compile_reports_why() {
    for (code, expected) in [
        ("const x = 1;", "did not create a server"),
        ("module.exports = (req, res) => {", "SyntaxError"),
        ("null.x", "TypeError"),
    ] {
        let served = Served::new(code, &[]);
        let outcome = served.run.await.unwrap();
        let error = support::error_of(&outcome);
        assert!(error.contains(expected), "{code}: {error}");
    }
}
