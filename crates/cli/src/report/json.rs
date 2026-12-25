//! File JSON cùng dạng với Newman, để script và công cụ CI đang đọc báo cáo của Newman dùng tiếp được.

use std::time::{Duration, SystemTime};

use s1post_core::{Exchange, Scope, Variable};
use s1post_model::{Collection, Item, Node};
use s1post_runner::{
    ItemInfo, ItemOutcome, ItemReport, SendFailure, TestReport, find_item, reason_phrase,
};
use s1post_script::{Phase, ScriptError, TestStatus};
use serde_json::{Map, Value, json};

use super::RunRecord;
use crate::{
    broken::{Broken, broken},
    clock::millis,
    ledger::{Count, Results, Times},
    masks::Masks,
    text::decode,
};

pub fn write(run: &RunRecord, masks: &Masks) -> Value {
    let items = run.results.items.iter();
    let executions = items.map(|r| execution(run, &r.report, masks));
    let failures = run
        .results
        .items
        .iter()
        .flat_map(|r| failures(run, &r.report));
    let mut report = json!({
        "collection": run.collection.to_value(),
        "environment": scope(&run.scopes.environment),
        "globals": scope(&run.scopes.globals),
        "run": {
            "stats": stats(&run.results),
            "timings": timings(run),
            "executions": executions.collect::<Vec<_>>(),
            "transfers": {"responseTotal": run.results.stats.received},
            "failures": failures.collect::<Vec<_>>(),
            "error": run.cut_off().map(|message| json!({"name": "Error", "message": message})),
        }
    });
    hide_credentials(&mut report, masks);
    masks.value(report)
}

fn scope(scope: &Scope) -> Value {
    let variable = |variable: &Variable| {
        json!({
            "type": variable.kind.as_deref().unwrap_or("any"),
            "value": variable.value,
            "key": variable.key,
        })
    };
    json!({
        "id": scope.id,
        "name": scope.name,
        "values": scope.values.iter().map(variable).collect::<Vec<_>>(),
    })
}

fn stats(results: &Results) -> Value {
    let stats = &results.stats;
    let reports = || results.items.iter().map(|record| &record.report);
    let count = |total: u64, failed: u64| json!({"total": total, "pending": 0, "failed": failed});
    let failed_in = |phase: Phase| {
        let all = reports().flat_map(|report| &report.script_errors);
        all.filter(|failure| failure.phase == phase).count() as u64
    };
    let before: u64 = reports().map(|r| u64::from(r.scripts.before_request)).sum();
    let test: u64 = reports().map(|r| u64::from(r.scripts.test)).sum();
    let items = results.items.len() as u64;
    let Count { total, failed } = stats.tests;
    json!({
        "iterations": count(stats.iterations.total, 0),
        "items": count(items, 0),
        "scripts": count(before + test, stats.script_errors),
        "prerequests": count(items, 0),
        "requests": count(stats.requests.total, stats.requests.failed),
        "tests": count(items - stats.skipped_requests, 0),
        "assertions": count(total + stats.skipped_tests, failed),
        "testScripts": count(test, failed_in(Phase::Test)),
        "prerequestScripts": count(before, failed_in(Phase::PreRequest)),
    })
}

fn timings(run: &RunRecord) -> Value {
    let hops = || {
        let answered = run.results.items.iter().filter_map(|r| r.report.exchange());
        answered.map(|exchange| exchange.last().timings)
    };
    let mut view = Map::new();
    let mut put = |name: &str, times: Times| {
        let parts = [
            ("Average", times.average()),
            ("Min", times.min),
            ("Max", times.max),
            ("Sd", times.deviation()),
        ];
        for (part, spent) in parts {
            view.insert(format!("{name}{part}"), millis(spent).into());
        }
    };
    put("response", run.results.stats.times);
    put("dns", hops().filter_map(|t| t.dns).collect());
    put("firstByte", hops().map(|t| t.wait).collect());
    view.insert("started".to_owned(), epoch(run.started_at).into());
    let completed = epoch(run.started_at + run.elapsed);
    view.insert("completed".to_owned(), completed.into());
    Value::Object(view)
}

fn epoch(at: SystemTime) -> u64 {
    let since = at.duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or(Duration::ZERO).as_millis() as u64
}

fn cursor(run: &RunRecord, report: &ItemReport) -> Value {
    json!({
        "position": report.position,
        "iteration": report.iteration,
        "length": run.requests,
        "cycles": run.iterations,
    })
}

fn execution(run: &RunRecord, report: &ItemReport, masks: &Masks) -> Value {
    let mut view = json!({
        "cursor": cursor(run, report),
        "item": source(&run.collection, &report.item),
        "request": report.request,
        "id": report.item.id,
    });
    if let Some(exchange) = report.exchange() {
        view["response"] = response(exchange, masks);
    }
    if let Some(error) = request_error(report) {
        view["requestError"] = error;
    }
    for (key, phase) in [
        ("prerequestScript", Phase::PreRequest),
        ("testScript", Phase::Test),
    ] {
        let errors = report.script_errors.iter().filter(|f| f.phase == phase);
        let errors: Vec<_> = errors
            .map(|failure| json!({"error": script_error(&failure.error)}))
            .collect();
        if !errors.is_empty() {
            view[key] = errors.into();
        }
    }
    if !report.tests.is_empty() {
        view["assertions"] = report.tests.iter().map(assertion).collect();
    }
    view
}

/// Request như trong file collection.
fn source(collection: &Collection, info: &ItemInfo) -> Value {
    let alone = |item: &Item| {
        let only = Collection {
            nodes: vec![Node::Item(Box::new(item.clone()))],
            ..Collection::default()
        };
        only.to_value()["item"][0].take()
    };
    find_item(collection, info).map_or_else(|| json!({"id": info.id, "name": info.name}), alone)
}

fn response(exchange: &Exchange, masks: &Masks) -> Value {
    let response = exchange.response();
    // Phải che trước khi đổi thành mảng số, vì sau đó không còn nhận ra bí mật được nữa.
    let body = match decode(&response.body, response.headers.get("Content-Type")) {
        Some(text) => {
            let shown = masks.body(&text);
            // Không che gì thì giữ đúng từng byte, kể cả khi body không phải UTF-8.
            if shown == text {
                response.body.to_vec()
            } else {
                shown.into_bytes()
            }
        }
        None if masks.allows(&response.body) => response.body.to_vec(),
        None => vec![],
    };
    let headers = response.headers.iter();
    json!({
        "status": match response.reason.as_str() {
            "" => reason_phrase(response.status),
            reason => reason,
        },
        "code": response.status,
        "header": headers
            .map(|header| json!({"key": header.name, "value": header.value}))
            .collect::<Vec<_>>(),
        "stream": {"type": "Buffer", "data": body},
        "cookie": [],
        "responseTime": exchange.total_time().as_millis() as u64,
        "responseSize": response.body_bytes,
    })
}

fn assertion(test: &TestReport) -> Value {
    let mut view = json!({
        "assertion": test.result.name,
        "skipped": test.result.status == TestStatus::Skipped,
    });
    if let TestStatus::Failed(error) = &test.result.status {
        view["error"] = assertion_error(test, error);
    }
    view
}

fn assertion_error(test: &TestReport, error: &ScriptError) -> Value {
    json!({
        "name": error.name,
        "index": test.result.index,
        "test": test.result.name,
        "message": error.message,
        "stack": error.stack,
    })
}

fn script_error(error: &ScriptError) -> Value {
    json!({"type": "Error", "name": error.name, "message": error.message, "stack": error.stack})
}

fn request_error(report: &ItemReport) -> Option<Value> {
    let mut error = json!({"name": "Error", "message": report.error()?});
    if let ItemOutcome::Failed(cause) = &report.outcome {
        error["code"] = cause.error.code().into();
    }
    Some(error)
}

fn send_error(failure: &SendFailure) -> Value {
    let message = format!("{}: {}", failure.request, failure.reason);
    json!({"name": "Error", "code": failure.code, "message": message})
}

fn failures(run: &RunRecord, report: &ItemReport) -> Vec<Value> {
    let script = |phase| match phase {
        Phase::PreRequest => "prerequest-script",
        Phase::Test => "test-script",
    };
    let describe = |problem| match problem {
        Broken::Test(test, error) => {
            let at = format!("assertion:{} in {}", test.result.index, script(test.phase));
            (assertion_error(test, error), at)
        }
        Broken::Script(failure) => (
            script_error(&failure.error),
            script(failure.phase).to_owned(),
        ),
        Broken::Send(failure) => (send_error(failure), "request".to_owned()),
        Broken::Request(_) => (request_error(report).into(), "request".to_owned()),
    };
    // Newman chép cả collection vào từng chỗ hỏng. Ở đây chỉ ghi tên cấp cha cho file khỏi phình to.
    let parent = json!({"name": report.item.parents.last()});
    broken(report)
        .into_iter()
        .map(describe)
        .map(|(error, at)| {
            json!({
                "error": error,
                "at": at,
                "source": source(&run.collection, &report.item),
                "parent": parent,
                "cursor": cursor(run, report),
            })
        })
        .collect()
}

/// Che bí mật theo tên của ô chứa nó. Phần còn nguyên {{biến}} thì để lại.
fn hide_credentials(value: &mut Value, masks: &Masks) {
    let field = |name: &str, text: &str| masks.field(name, text);
    match value {
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| hide_credentials(item, masks)),
        Value::Object(fields) => {
            for (key, value) in fields {
                match (key.as_str(), value) {
                    ("auth", Value::Object(auth)) => {
                        for (kind, params) in auth {
                            // Kiểu apikey để khóa trong tham số tên là "value".
                            let is_key = kind == "apikey";
                            hide_fields(params, |name, text| match name {
                                "value" if is_key => masks.named("key", text),
                                "key" if is_key => masks.text(text),
                                name => masks.named(name, text),
                            });
                        }
                    }
                    ("url", Value::String(url)) => *url = masks.url(url),
                    ("url", Value::Object(url)) => {
                        if let Some(Value::String(raw)) = url.get_mut("raw") {
                            *raw = masks.url(raw);
                        }
                        url.values_mut().for_each(|part| hide_fields(part, field));
                    }
                    ("raw", Value::String(raw)) => *raw = masks.body(raw),
                    ("graphql", Value::Object(graphql)) => {
                        graphql
                            .values_mut()
                            .for_each(|part| hide_fields(part, field));
                    }
                    ("header" | "urlencoded" | "formdata" | "variable" | "values", pairs) => {
                        hide_fields(pairs, field);
                    }
                    (_, value) => hide_credentials(value, masks),
                }
            }
        }
        _ => {}
    }
}

/// Các ô có tên, dạng `[{"key": tên, "value": giá trị}]` hoặc `{tên: giá trị}`.
fn hide_fields(fields: &mut Value, hide: impl Fn(&str, &str) -> String) {
    let hide = |name: &str, value: &mut Value| {
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => return,
        };
        let shown = hide(name, &text);
        if shown != text {
            *value = shown.into();
        }
    };
    match fields {
        Value::Array(pairs) => {
            for pair in pairs {
                let Some(name) = pair["key"].as_str().map(str::to_owned) else {
                    continue;
                };
                // Người dùng đã nói đây là bí mật thì che dù tên nó là gì.
                let name = if pair["type"] == "secret" {
                    "secret"
                } else {
                    &name
                };
                hide(name, &mut pair["value"]);
            }
        }
        Value::Object(fields) => {
            for (name, value) in fields {
                hide(name, value);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;

    use super::*;
    use crate::sample;

    fn report() -> Value {
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        write(&sample::run_record(), &masks)
    }

    #[test]
    fn has_the_numbers_newman_has() {
        let report = report();
        let total = |name: &str| {
            let count = &report["run"]["stats"][name];
            assert_eq!(count["pending"], 0);
            (
                count["total"].as_u64().unwrap(),
                count["failed"].as_u64().unwrap(),
            )
        };
        assert_eq!(total("iterations"), (1, 0));
        assert_eq!(total("items"), (4, 0));
        assert_eq!(total("requests"), (4, 1));
        assert_eq!(total("assertions"), (3, 1));
        assert_eq!(total("scripts"), (8, 1));
        assert_eq!(total("testScripts"), (4, 1));
        assert_eq!(total("prerequestScripts"), (4, 0));
        let timings = &report["run"]["timings"];
        assert_eq!(timings["responseAverage"], 22.0);
        assert_eq!(timings["dnsMax"], 1.0);
        assert_eq!(timings["started"], sample::START * 1000);
        assert_eq!(timings["completed"], sample::START * 1000 + 150);
    }

    #[test]
    fn an_execution_has_the_shape_newman_writes() {
        let report = report();
        let executions = report["run"]["executions"].as_array().unwrap();
        let login = &executions[0];
        assert_eq!(login["item"]["id"], "i1");
        assert_eq!(
            login["cursor"],
            json!({"position": 0, "iteration": 0, "length": 4, "cycles": 1})
        );
        assert_eq!(login["response"]["code"], 200);
        assert_eq!(login["response"]["status"], "OK");
        assert_eq!(login["response"]["responseTime"], 22);
        assert_eq!(login["response"]["stream"]["type"], "Buffer");
        assert_eq!(
            login["assertions"],
            json!([{"assertion": "có token", "skipped": false}])
        );

        let show = &executions[1];
        assert_eq!(show["assertions"][0]["error"]["test"], "trả về <200>");
        assert_eq!(show["assertions"][1]["skipped"], true);
        assert_eq!(show["testScript"][0]["error"]["name"], "TypeError");
        assert_eq!(show.get("prerequestScript"), None);

        let delete = &executions[2];
        assert_eq!(delete.get("response"), None);
        assert_eq!(delete["requestError"]["code"], "ECONNRESET");
    }

    #[test]
    fn every_failure_says_where_it_happened() {
        let report = report();
        let failures = report["run"]["failures"].as_array().unwrap();
        let places: Vec<_> = failures
            .iter()
            .map(|f| {
                (
                    f["source"]["name"].as_str().unwrap(),
                    f["at"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            places,
            [
                ("Xem đơn", "assertion:0 in test-script"),
                ("Xem đơn", "test-script"),
                ("Xóa đơn", "request"),
            ]
        );
        assert_eq!(failures[0]["parent"]["name"], "Đơn hàng");
        assert_eq!(failures[0]["error"]["message"], "expected 404 to equal 200");
    }

    #[test]
    fn no_password_is_written() {
        assert!(!report().to_string().contains(sample::SECRET));
        // Body nằm trong file dưới dạng mảng số nên phải che riêng.
        let stream = report()["run"]["executions"][0]["response"]["stream"]["data"].clone();
        let body: Vec<u8> = serde_json::from_value(stream).unwrap();
        assert_eq!(
            String::from_utf8(body).unwrap(),
            r#"{"token":"****","n":1.0}"#
        );

        let mut value = json!({"item": [{
            "auth": {"type": "basic", "basic": [
                {"key": "username", "value": "an"}, {"key": "password", "value": "x"}
            ]},
            "header": [
                {"key": "Authorization", "value": "Bearer abc"},
                {"key": "X-Token", "value": "{{token}}"}
            ]
        }, {"auth": {"type": "apikey", "apikey": [
            {"key": "key", "value": "X-Api"}, {"key": "value", "value": "abc"}
        ]}}, {
            "auth": {"type": "basic", "basic": {"username": "an", "password": "x"}},
            "url": {"raw": "http://an:x@h/?pin=12", "auth": {"user": "an", "password": "x"}, "query": [
                {"key": "pin", "value": 12}
            ]},
            "graphql": {"query": "q", "variables": {"password": "x", "n": 1}},
            "values": [{"key": "tên lạ", "value": 12, "type": "secret"}]
        }]});
        hide_credentials(&mut value, &Masks::new(Redactor::new()));
        assert_eq!(
            value,
            json!({"item": [{
                "auth": {"type": "basic", "basic": [
                    {"key": "username", "value": "an"}, {"key": "password", "value": "****"}
                ]},
                "header": [
                    {"key": "Authorization", "value": "Bearer ****"},
                    {"key": "X-Token", "value": "{{token}}"}
                ]
            }, {"auth": {"type": "apikey", "apikey": [
                {"key": "key", "value": "X-Api"}, {"key": "value", "value": "****"}
            ]}}, {
                "auth": {"type": "basic", "basic": {"username": "an", "password": "****"}},
                "url": {"raw": "http://an:****@h/?pin=****", "auth": {"user": "an", "password": "****"}, "query": [
                    {"key": "pin", "value": "****"}
                ]},
                "graphql": {"query": "q", "variables": {"password": "****", "n": 1}},
                "values": [{"key": "tên lạ", "value": "****", "type": "secret"}]
            }]})
        );
    }
}
