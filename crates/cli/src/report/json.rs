//! JSON file shaped like Newman's, so scripts and CI tools that read its report keep working.

mod credentials;

use std::{
    io::{self, Write},
    time::{Duration, SystemTime},
};

use s1post_core::{Exchange, Scope, Variable};
use s1post_model::{Collection, Item, Node};
use s1post_runner::{ItemOutcome, ItemReport, SendFailure, TestReport, items, status_text};
use s1post_script::{Phase, ScriptError, TestStatus};
use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value, json};

use super::RunRecord;
use crate::{
    body::decode,
    broken::{Broken, broken},
    clock::millis,
    ledger::{Count, Results, Times},
    masks::Masks,
};
use credentials::hide_credentials;

/// Written piece by piece, because a large body as a number array grows a hundredfold in memory.
pub fn write(run: &RunRecord, masks: &Masks, out: &mut dyn Write) -> io::Result<()> {
    let items = items(&run.collection);
    Ok(serde_json::to_writer(out, &View { run, masks, items })?)
}

struct View<'a> {
    run: &'a RunRecord,
    masks: &'a Masks,
    /// Every request of the collection, looked up by `ItemInfo::index`.
    items: Vec<&'a Item>,
}

impl Serialize for View<'_> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let scopes = &self.run.scopes;
        let mut view = to.serialize_map(None)?;
        view.serialize_entry("collection", &self.safe(self.run.collection.to_value()))?;
        view.serialize_entry("environment", &self.safe(scope(&scopes.environment)))?;
        view.serialize_entry("globals", &self.safe(scope(&scopes.globals)))?;
        view.serialize_entry("run", &Run(self))?;
        view.end()
    }
}

struct Run<'a>(&'a View<'a>);

impl Serialize for Run<'_> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let run = self.0.run;
        let reports = || run.results.items.iter().map(|record| &*record.report);
        let error = run
            .cut_off()
            .map(|message| json!({"name": "Error", "message": message}));
        let mut view = to.serialize_map(None)?;
        view.serialize_entry("stats", &stats(&run.results))?;
        view.serialize_entry("timings", &timings(run))?;
        view.serialize_entry(
            "executions",
            &Each(|| reports().map(|report| self.0.execution(report))),
        )?;
        let received = json!({"responseTotal": run.results.stats.received});
        view.serialize_entry("transfers", &received)?;
        view.serialize_entry(
            "failures",
            &Each(|| reports().flat_map(|report| self.0.failures(report))),
        )?;
        view.serialize_entry("error", &self.0.safe(error.into()))?;
        view.end()
    }
}

/// Each element is built just before writing, so the whole list is never held.
struct Each<F>(F);

impl<I: Iterator<Item: Serialize>, F: Fn() -> I> Serialize for Each<F> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_seq((self.0)())
    }
}

#[derive(Serialize)]
struct Execution {
    #[serde(flatten)]
    about: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    response: Option<Answer>,
    #[serde(flatten)]
    results: Map<String, Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(flatten)]
    head: Value,
    stream: Stream,
    cookie: [u8; 0],
    response_time: u64,
    response_size: u64,
}

/// How Node writes a Buffer: an array of numbers, one per byte.
#[derive(Serialize)]
struct Stream {
    r#type: &'static str,
    data: Vec<u8>,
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

impl View<'_> {
    fn safe(&self, mut value: Value) -> Value {
        hide_credentials(&mut value, self.masks);
        self.masks.value(value)
    }

    fn execution(&self, report: &ItemReport) -> Execution {
        let about = json!({
            "cursor": cursor(self.run, report),
            "item": self.source(report),
            "request": report.request,
            "id": report.item.id,
        });
        let mut results = Map::new();
        if let Some(error) = request_error(report) {
            results.insert("requestError".to_owned(), error);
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
                results.insert(key.to_owned(), errors.into());
            }
        }
        if !report.tests.is_empty() {
            let assertions = report.tests.iter().map(assertion).collect();
            results.insert("assertions".to_owned(), assertions);
        }
        // The format has no such field. Without it only the person at the screen would know.
        if !report.warnings.is_empty() {
            results.insert("warnings".to_owned(), report.warnings.clone().into());
        }
        let results = results.into_iter().map(|(k, v)| (k, self.safe(v)));
        Execution {
            about: self.safe(about),
            response: report.exchange().map(|exchange| self.answer(exchange)),
            results: results.collect(),
        }
    }

    /// The request as in the collection file.
    fn source(&self, report: &ItemReport) -> Value {
        let alone = |item: &Item| {
            let only = Collection {
                nodes: vec![Node::Item(Box::new(item.clone()))],
                ..Collection::default()
            };
            only.to_value()["item"][0].take()
        };
        let info = &report.item;
        let item = self.items.get(info.index);
        item.map_or_else(
            || json!({"id": info.id, "name": info.name}),
            |item| alone(item),
        )
    }

    fn answer(&self, exchange: &Exchange) -> Answer {
        let response = exchange.response();
        // Mask before turning into numbers, since secrets cannot be recognised afterwards.
        let body = match decode(&response.body, response.headers.get("Content-Type")) {
            Some(text) => {
                let shown = self.masks.body(&text);
                // With nothing to mask, keep every byte exactly, even when the body is not UTF-8.
                if shown == text {
                    response.body.to_vec()
                } else {
                    shown.into_bytes()
                }
            }
            None if self.masks.allows(&response.body) => response.body.to_vec(),
            None => vec![],
        };
        let headers = response.headers.iter();
        let head = json!({
            "status": status_text(response),
            "code": response.status,
            "header": headers
                .map(|header| json!({"key": header.name, "value": header.value}))
                .collect::<Vec<_>>(),
        });
        Answer {
            head: self.safe(head),
            stream: Stream {
                r#type: "Buffer",
                data: body,
            },
            cookie: [],
            response_time: exchange.total_time().as_millis() as u64,
            response_size: response.body_bytes,
        }
    }

    fn failures(&self, report: &ItemReport) -> Vec<Value> {
        let script = |phase| match phase {
            Phase::PreRequest => "prerequest-script",
            Phase::Test | Phase::Mock => "test-script",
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
        // The format repeats the whole collection into every failure. Only the parent name is written here, to keep the file small.
        let parent = json!({"name": report.item.parents.last()});
        broken(report)
            .into_iter()
            .map(describe)
            .map(|(error, at)| {
                self.safe(json!({
                    "error": error,
                    "at": at,
                    "source": self.source(report),
                    "parent": parent,
                    "cursor": cursor(self.run, report),
                }))
            })
            .collect()
    }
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

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;

    use super::*;
    use crate::sample;

    fn report() -> Value {
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        written(&sample::run_record(), &masks)
    }

    fn written(run: &RunRecord, masks: &Masks) -> Value {
        let mut out = vec![];
        write(run, masks, &mut out).unwrap();
        serde_json::from_slice(&out).unwrap()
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
            json!([{"assertion": "has a token", "skipped": false}])
        );

        let show = &executions[1];
        assert_eq!(show["assertions"][0]["error"]["test"], "returns <200>");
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
                ("Get order", "assertion:0 in test-script"),
                ("Get order", "test-script"),
                ("Delete order", "request"),
            ]
        );
        assert_eq!(failures[0]["parent"]["name"], "Orders");
        assert_eq!(failures[0]["error"]["message"], "expected 404 to equal 200");
    }

    #[test]
    fn no_password_is_written() {
        assert!(!report().to_string().contains(sample::SECRET));
        // The body is in the file as a number array, so it is masked separately.
        let stream = report()["run"]["executions"][0]["response"]["stream"]["data"].clone();
        let body: Vec<u8> = serde_json::from_value(stream).unwrap();
        assert_eq!(
            String::from_utf8(body).unwrap(),
            r#"{"token":"****","n":1.0}"#
        );
    }
}
