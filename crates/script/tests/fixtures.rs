//! Compares results with the reference ones. To regenerate the data, see the top of tests/fixtures/generate.mjs.

mod support;

use std::{collections::HashMap, path::Path, sync::Arc, time::Duration};

use apivo_core::{Headers, Scope, Scopes};
use apivo_script::{
    Context, CookieView, Engine, EngineConfig, Extension, Host, NextRequest, Outcome, Phase,
    ResponseView, Script, ScriptError, TestStatus,
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use support::FakeHost;

#[derive(Deserialize)]
struct Case {
    name: String,
    phase: String,
    script: String,
    context: CaseContext,
    replies: HashMap<String, CaseReply>,
    expected: Value,
}

#[derive(Deserialize)]
struct CaseContext {
    scopes: CaseScopes,
    request: Value,
    cookies: Vec<CookieView>,
    response: Option<CaseReply>,
}

#[derive(Deserialize)]
struct CaseScopes {
    environment: Value,
    globals: Value,
    data: Value,
    collection: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaseReply {
    status: u16,
    reason: String,
    headers: Vec<(String, String)>,
    body_base64: String,
}

impl CaseReply {
    fn view(&self) -> ResponseView {
        let body = BASE64_STANDARD.decode(&self.body_base64).unwrap();
        let mut headers = Headers::new();
        for (name, value) in &self.headers {
            headers.push(name, value);
        }
        ResponseView {
            status: self.status,
            reason: self.reason.clone(),
            headers,
            size: body.len() as u64,
            body: body.into(),
            time_ms: 12,
        }
    }
}

fn scope(values: &Value, name: Option<&str>) -> Scope {
    Scope {
        name: name.map(String::from),
        values: serde_json::from_value(values.clone()).unwrap(),
        ..Scope::default()
    }
}

impl Case {
    fn script(&self) -> Script {
        let scopes = &self.context.scopes;
        Script {
            phase: if self.phase == "test" {
                Phase::Test
            } else {
                Phase::PreRequest
            },
            source: self.script.clone(),
            name: "req".into(),
            context: Context {
                request_id: "r1".into(),
                request_name: "req".into(),
                iteration: 0,
                iteration_count: 1,
                location: vec!["c".into(), "req".into()],
                owner: "req".into(),
                scopes: Scopes {
                    environment: scope(&scopes.environment, Some("env-name")),
                    globals: scope(&scopes.globals, Some("globals-name")),
                    collection: scope(&scopes.collection, None),
                    data: scope(&scopes.data, None),
                    local: Scope::default(),
                },
                request: self.context.request.clone(),
                response: self.context.response.as_ref().map(CaseReply::view),
                cookies: self.context.cookies.clone(),
                veil: None,
            },
            timeout: Some(Duration::from_secs(20)),
        }
    }

    fn host(&self) -> FakeHost {
        FakeHost {
            jar: self.context.cookies.clone().into(),
            replies: self
                .replies
                .iter()
                .map(|(path, reply)| (path.clone(), reply.view()))
                .collect(),
            ..FakeHost::default()
        }
    }
}

fn error(error: &ScriptError) -> Value {
    json!({ "name": error.name, "message": error.message })
}

/// Our result, in the same shape as the `expected` part of a fixture.
fn actual(outcome: &Outcome, host: &FakeHost) -> Value {
    // The fixture generator sorts tests by sequence number.
    let mut tests: Vec<_> = outcome.tests.iter().collect();
    tests.sort_by_key(|test| test.index);
    let tests: Vec<Value> = tests
        .into_iter()
        .map(|test| {
            let (status, failure) = match &test.status {
                TestStatus::Passed => ("passed", Value::Null),
                TestStatus::Skipped => ("skipped", Value::Null),
                TestStatus::Failed(failure) => ("failed", error(failure)),
            };
            json!({ "index": test.index, "name": test.name, "status": status, "error": failure })
        })
        .collect();
    let values = |scope: &Scope| -> Vec<Value> {
        let show = |variable: &apivo_core::Variable| {
            let mut item = json!({ "key": variable.key, "value": variable.value });
            if variable.disabled {
                item["disabled"] = json!(true);
            }
            item
        };
        scope.values.iter().map(show).collect()
    };
    json!({
        "tests": tests,
        "console": host.lines(),
        "error": outcome.error.as_ref().map(error),
        "scopes": {
            "local": values(&outcome.scopes.local),
            "environment": values(&outcome.scopes.environment),
            "globals": values(&outcome.scopes.globals),
            "collection": values(&outcome.scopes.collection),
        },
        "request": wire_request(&outcome.request),
        "sent": host.sent.lock().unwrap().iter().map(wire_request).collect::<Vec<_>>(),
        "next": outcome.next_request.as_ref().map(|next| match next {
            NextRequest::Stop => json!({ "to": null }),
            NextRequest::Go(name) => json!({ "to": name }),
        }),
        "visualizer": outcome.visualizer.as_ref().map(|visualizer| json!({
            "template": visualizer.template,
            "data": visualizer.data,
            "options": visualizer.options,
        })),
    })
}

/// Keeps only what affects the request on the wire. The reference captures the request right before sending, so it has
/// replaced path variables, dropped disabled parameters and added its headers.
fn wire_request(request: &Value) -> Value {
    if request.is_null() {
        return Value::Null;
    }
    let enabled = |list: &Value| -> Vec<Value> {
        let items = list.as_array().into_iter().flatten();
        items
            .filter(|item| item["disabled"] != true && item["system"] != true)
            .cloned()
            .collect()
    };
    let pair = |item: Value| json!([item["key"], item["value"]]);
    let body = &request["body"];
    let mode = body["mode"].as_str().unwrap_or_default();
    let content = match &body[mode] {
        list @ Value::Array(_) => enabled(list).into_iter().map(pair).collect(),
        other => other.clone(),
    };
    let auth = &request["auth"];
    let kind = auth["type"].as_str().unwrap_or("noauth");
    let headers: Vec<Value> = enabled(&request["header"]).into_iter().map(pair).collect();
    json!({
        "method": request["method"],
        "url": wire_url(&request["url"]),
        "headers": headers,
        "body": if content.is_null() || content == "" { Value::Null } else { json!([mode, content]) },
        "auth": if kind == "noauth" { Value::Null } else {
            let params: Vec<Value> = enabled(&auth[kind]).into_iter().map(pair).collect();
            json!([kind, params])
        },
    })
}

fn wire_url(url: &Value) -> String {
    if let Some(text) = url.as_str() {
        return text.into();
    }
    let text = |value: &Value| value.as_str().map_or(value.to_string(), String::from);
    let segment = |part: &Value| {
        let part = text(part);
        let variables = url["variable"].as_array().into_iter().flatten();
        let mut known =
            variables.filter(|variable| Some(&*text(&variable["key"])) == part.strip_prefix(':'));
        known
            .next()
            .map_or(part.clone(), |variable| text(&variable["value"]))
    };
    let mut out = String::new();
    if let Some(protocol) = url["protocol"].as_str() {
        out += &format!("{protocol}://");
    }
    if let Some(user) = url["auth"]["user"].as_str() {
        out += &format!("{user}:{}@", text(&url["auth"]["password"]));
    }
    let host: Vec<String> = url["host"]
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .collect();
    out += &host.join(".");
    if !url["port"].is_null() {
        out += &format!(":{}", text(&url["port"]));
    }
    match &url["path"] {
        Value::Array(parts) => {
            for part in parts {
                out += &format!("/{}", segment(part));
            }
        }
        Value::String(path) => out += &format!("/{}", path.trim_start_matches('/')),
        _ => {}
    }
    let query = url["query"].as_array().into_iter().flatten();
    let query: Vec<String> = query
        .filter(|param| param["disabled"] != true)
        .map(|param| match &param["value"] {
            Value::Null => text(&param["key"]),
            value => format!("{}={}", text(&param["key"]), text(value)),
        })
        .collect();
    if !query.is_empty() {
        out += &format!("?{}", query.join("&"));
    }
    if let Some(hash) = url["hash"].as_str() {
        out += &format!("#{hash}");
    }
    out
}

fn expected(case: &Case) -> Value {
    let mut expected = case.expected.clone();
    // After a response, changing the request no longer means anything, so the reference does not report it.
    if case.phase == "test" || expected["request"].is_null() {
        expected["request"] = Value::Null;
    } else {
        expected["request"] = wire_request(&expected["request"]);
    }
    let sent = expected["sent"]
        .as_array()
        .unwrap()
        .iter()
        .map(wire_request)
        .collect();
    expected["sent"] = Value::Array(sent);
    if let Value::Object(visualizer) = &mut expected["visualizer"] {
        for key in ["data", "options"] {
            visualizer.entry(key).or_insert(Value::Null);
        }
    }
    expected
}

fn dynamic(name: &str) -> Option<String> {
    let value = match name {
        "$guid" => "0f8fad5b-d9cb-469f-a165-70867728950e",
        "$timestamp" => "1700000000",
        "$randomInt" => "42",
        _ => return None,
    };
    Some(value.into())
}

/// This group uses `Buffer`, `URL`, `crypto.subtle`…, so it only runs with the webapi crate.
const NEEDS_WEBAPI: &str = "with_webapi";

/// Installing the webapi crate must not change the result of scripts that do not use it.
async fn check(group: &str) {
    if group != NEEDS_WEBAPI {
        check_with(group, vec![]).await;
    }
    check_with(group, vec![apivo_webapi::install]).await;
}

async fn check_with(group: &str, extensions: Vec<Extension>) {
    let setup = if extensions.is_empty() {
        "without webapi"
    } else {
        "with webapi"
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/expected")
        .join(format!("{group}.json"));
    let cases: Vec<Case> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(!cases.is_empty());
    let engine = Engine::new(EngineConfig {
        dynamic: Arc::new(dynamic),
        extensions,
        ..EngineConfig::default()
    })
    .unwrap();
    let mut wrong = vec![];
    for case in &cases {
        let host = Arc::new(case.host());
        let outcome = engine
            .run(case.script(), Arc::clone(&host) as Arc<dyn Host>)
            .await;
        let expected = expected(case);
        let mut actual = actual(&outcome, &host);
        if expected["request"].is_null() {
            actual["request"] = Value::Null;
        }
        for (part, expected) in expected.as_object().unwrap() {
            if actual[part] != *expected {
                let name = &case.name;
                wrong.push(format!(
                    "{name}, {part}\n  Postman: {expected}\n  ta:      {}",
                    actual[part]
                ));
            }
        }
    }
    let total = cases.len();
    assert!(
        wrong.is_empty(),
        "{group}, {setup}: {} differences among {total} scripts\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

macro_rules! groups {
    ($($group:ident)*) => {
        $(#[tokio::test]
        async fn $group() {
            check(stringify!($group)).await;
        })*

        #[test]
        fn every_group_is_checked() {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/expected");
            let mut found: Vec<String> = std::fs::read_dir(folder)
                .unwrap()
                .map(|entry| entry.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned())
                .collect();
            found.sort();
            assert_eq!(found, [$(stringify!($group)),*]);
        }
    };
}

groups! {
    assertions console cookies edge_cases errors everyday flow json legacy libraries request response sdk
    send_request tests variables with_webapi
}
