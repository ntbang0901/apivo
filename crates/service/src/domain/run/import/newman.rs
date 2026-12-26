//! File JSON của Newman, cũng là dạng mà `s1post run` ghi ra.

use std::collections::HashMap;

use s1post_model::{Collection, Node, RequestDef};
use serde_json::Value;

use super::{Items, past_entry, text};
use crate::domain::{
    request::{
        Failure,
        report::{
            BodyPreview, HopResponse, HopView, Pair, ResponseView, ScriptPhase, ScriptProblem,
            SendReport, SendState, TestState, TestView, TimingsView,
        },
    },
    response::kind::ContentKind,
    run::{
        export::{Kept, Whole},
        record::short,
        result::{Detail, RowOutcome, RunItemInfo, RunRow, RunSetup, RunSource, RunState},
    },
};

pub(super) fn read(file: &Value) -> Whole {
    let collection = Collection::parse(file["collection"].to_string().as_bytes());
    let places = places(&collection.unwrap_or_default());
    let run = &file["run"];
    let started = run["timings"]["started"].as_f64().unwrap_or_default();
    let completed = run["timings"]["completed"].as_f64().unwrap_or(started);
    let name = text(&file["collection"]["info"]["name"]);
    let mut items = Items::default();
    let mut source = RunSource::Newman;
    let mut iterations = 1;
    let mut results = vec![];
    for one in run["executions"].as_array().into_iter().flatten() {
        let id = text(&one["item"]["id"]);
        let own = text(&one["item"]["name"]);
        let request = RequestDef::from_value(&one["request"]).unwrap_or_default();
        let key = if id.is_empty() {
            own.clone()
        } else {
            id.clone()
        };
        let item = items.place(key, || RunItemInfo {
            path: places
                .get(&id)
                .cloned()
                .unwrap_or_else(|| vec![name.clone()]),
            id: Some(id).filter(|id| !id.is_empty()),
            name: own,
            method: request.method.clone(),
        });
        let iteration = one["cursor"]["iteration"].as_u64().unwrap_or_default() as u32;
        iterations = iterations.max(iteration + 1);
        let kept = execution(one, &request, item, iteration);
        let hop = kept.detail.report.hops.first();
        let agent = hop.and_then(|hop| {
            let mut headers = hop.headers.iter();
            headers.find(|pair| pair.name.eq_ignore_ascii_case("user-agent"))
        });
        if agent.is_some_and(|pair| pair.value.starts_with("s1post/")) {
            source = RunSource::Cli;
        }
        results.push(kept);
    }
    let mut entry = past_entry(&name, started as i64, completed - started, source);
    entry.environment_name = text(&file["environment"]["name"]);
    if !run["error"].is_null() {
        entry.state = RunState::Interrupted;
    }
    Whole {
        entry,
        setup: RunSetup {
            iterations,
            ..RunSetup::default()
        },
        items: items.list,
        results,
        ..Whole::default()
    }
}

/// Request nằm trong những folder nào.
fn places(collection: &Collection) -> HashMap<String, Vec<String>> {
    fn walk(nodes: &[Node], path: &[String], found: &mut HashMap<String, Vec<String>>) {
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    let path = [path, std::slice::from_ref(&folder.name)].concat();
                    walk(&folder.nodes, &path, found);
                }
                Node::Item(item) => {
                    if let Some(id) = &item.id {
                        found.insert(id.clone(), path.to_vec());
                    }
                }
            }
        }
    }
    let mut found = HashMap::new();
    let root = [collection.name.clone()];
    walk(&collection.nodes, &root, &mut found);
    found
}

fn execution(one: &Value, request: &RequestDef, item: u32, iteration: u32) -> Kept {
    let answer = Some(&one["response"]).filter(|answer| answer["code"].is_u64());
    let body = answer.map(|answer| bytes(&answer["stream"]));
    let elapsed = answer.map_or(0.0, |answer| answer["responseTime"].as_f64().unwrap_or(0.0));
    let response = answer.map(|answer| response(answer, body.as_deref().unwrap_or_default()));
    let error = &one["requestError"];
    let error = error["message"].as_str().map(|message| Failure {
        code: text(&error["code"]),
        message: message.to_owned(),
        ..Failure::default()
    });
    let tests = one["assertions"].as_array().into_iter().flatten();
    let tests: Vec<TestView> = tests.map(test).collect();
    let mut script_errors = problems(&one["prerequestScript"], ScriptPhase::BeforeRequest);
    script_errors.extend(problems(&one["testScript"], ScriptPhase::AfterResponse));
    let warnings = one["warnings"].as_array().into_iter().flatten();
    let report = SendReport {
        state: match (&error, &response) {
            (Some(_), _) => SendState::Failed,
            (None, Some(_)) => SendState::Answered,
            (None, None) => SendState::Skipped,
        },
        hops: vec![hop(request, response.as_ref(), elapsed)],
        warnings: warnings.map(text).collect(),
        elapsed,
        response,
        error,
        tests,
        script_errors,
        ..SendReport::default()
    };
    let (text, base64) = match body.map(String::from_utf8) {
        Some(Ok(text)) => (Some(text), None),
        Some(Err(bytes)) => {
            use base64::{Engine, engine::general_purpose::STANDARD};
            (None, Some(STANDARD.encode(bytes.as_bytes())))
        }
        None => (None, None),
    };
    Kept {
        row: row(&report, item, iteration),
        detail: Detail {
            report,
            ..Detail::default()
        },
        text,
        base64,
    }
}

pub(super) fn row(report: &SendReport, item: u32, iteration: u32) -> RunRow {
    let count = |state: TestState| {
        let tests = report.tests.iter();
        tests.filter(|test| test.state == state).count() as u32
    };
    let (passed, failed) = (count(TestState::Passed), count(TestState::Failed));
    let broken = failed > 0 || !report.script_errors.is_empty();
    let test = report
        .tests
        .iter()
        .find(|test| test.state == TestState::Failed);
    let test = test.map(|test| match &test.message {
        Some(message) => format!("{}: {message}", test.name),
        None => test.name.clone(),
    });
    let script = report.script_errors.first();
    let script = script.map(|problem| format!("{}: {}", problem.name, problem.message));
    let error = report.error.as_ref().map(|error| error.message.clone());
    RunRow {
        iteration,
        item,
        outcome: match report.state {
            SendState::Failed | SendState::NotSent | SendState::Cancelled => RowOutcome::Error,
            _ if broken => RowOutcome::Failed,
            SendState::Skipped => RowOutcome::Skipped,
            SendState::Answered => RowOutcome::Passed,
        },
        status: report.response.as_ref().map(|response| response.status),
        elapsed: report.elapsed,
        size: report.response.as_ref().map_or(0, |response| response.size),
        passed,
        tests: passed + failed,
        attempt: 1,
        warnings: report.warnings.len() as u32,
        problem: error.or(test).or(script).map(short),
        ..RunRow::default()
    }
}

fn bytes(stream: &Value) -> Vec<u8> {
    if let Some(text) = stream.as_str() {
        return text.as_bytes().to_vec();
    }
    let data = stream["data"].as_array().or(stream.as_array());
    let byte = |value: &Value| value.as_u64().and_then(|byte| u8::try_from(byte).ok());
    data.into_iter().flatten().filter_map(byte).collect()
}

fn pairs(list: &Value) -> Vec<Pair> {
    let list = list.as_array().into_iter().flatten();
    let pair = |one: &Value| Pair {
        name: text(&one["key"]),
        value: text(&one["value"]),
        secret: false,
    };
    list.map(pair).collect()
}

fn response(answer: &Value, body: &[u8]) -> ResponseView {
    let headers = pairs(&answer["header"]);
    let kind = |pair: &&Pair| pair.name.eq_ignore_ascii_case("content-type");
    let mime = headers.iter().find(kind).map_or("", |pair| &pair.value);
    let mime = mime.split(';').next().unwrap_or_default().trim();
    let mime = mime.to_ascii_lowercase();
    ResponseView {
        status: answer["code"].as_u64().unwrap_or_default() as u16,
        reason: text(&answer["status"]),
        language: ContentKind::guess(&mime, body),
        size: body.len() as u64,
        body_bytes: answer["responseSize"].as_u64().unwrap_or(body.len() as u64),
        headers,
        mime,
        ..ResponseView::default()
    }
}

fn hop(request: &RequestDef, response: Option<&ResponseView>, elapsed: f64) -> HopView {
    let headers = request.headers.iter().filter(|header| !header.disabled);
    HopView {
        method: request.method.clone(),
        url: request.url.text(),
        headers: headers
            .map(|header| Pair {
                name: header.key.clone(),
                value: header.value.clone().unwrap_or_default(),
                secret: false,
            })
            .collect(),
        response: response.map(|response| HopResponse {
            status: response.status,
            reason: response.reason.clone(),
            headers: response.headers.clone(),
            body_bytes: response.body_bytes,
            body: BodyPreview {
                bytes: response.size,
                ..BodyPreview::default()
            },
            ..HopResponse::default()
        }),
        timings: TimingsView {
            wait: elapsed,
            total: elapsed,
            ..TimingsView::default()
        },
        ..HopView::default()
    }
}

fn test(one: &Value) -> TestView {
    let error = &one["error"];
    TestView {
        name: text(&one["assertion"]),
        state: match (one["skipped"] == true, error.is_object()) {
            (true, _) => TestState::Skipped,
            (false, true) => TestState::Failed,
            (false, false) => TestState::Passed,
        },
        message: error["message"].as_str().map(str::to_owned),
        phase: ScriptPhase::AfterResponse,
        ..TestView::default()
    }
}

fn problems(list: &Value, phase: ScriptPhase) -> Vec<ScriptProblem> {
    let list = list.as_array().into_iter().flatten();
    let errors = list
        .map(|one| &one["error"])
        .filter(|error| error.is_object());
    errors
        .map(|error| ScriptProblem {
            phase,
            name: text(&error["name"]),
            message: text(&error["message"]),
            stack: error["stack"].as_str().map(str::to_owned),
            ..ScriptProblem::default()
        })
        .collect()
}
