//! Converts our result into the shape of tests/fixtures/shown.mjs.

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_core::{Scope, Variable};
use s1post_runner::{Event, ItemOutcome};
use s1post_script::{LogLevel, ScriptError, TestStatus};
use s1post_testkit::Recorded;
use serde_json::{Value, json};

use crate::support::Ran;

/// Our result, shaped like the `expected` part of a fixture.
pub fn shown(ran: &Ran, requests: &[Recorded]) -> Value {
    let mut console = vec![];
    let (mut items, mut tests, mut visualizers) = (vec![], vec![], vec![]);
    let (mut script_errors, mut network_errors) = (vec![], vec![]);
    for event in &ran.events {
        match event {
            Event::Console { level, values, .. } => {
                let mut line = vec![json!(level_name(*level))];
                line.extend(values.iter().cloned());
                console.push(line);
            }
            Event::ItemFinished(report) => {
                let item = format!("{} {}", report.iteration, report.item.name);
                for test in &report.tests {
                    let (status, error) = match &test.result.status {
                        TestStatus::Passed => ("passed", Value::Null),
                        TestStatus::Skipped => ("skipped", Value::Null),
                        TestStatus::Failed(error) => ("failed", failure(error)),
                    };
                    tests.push(json!({"item": item, "name": test.result.name, "status": status, "error": error}));
                }
                for problem in &report.script_errors {
                    let mut problem = failure(&problem.error);
                    problem["item"] = json!(item);
                    script_errors.push(problem);
                }
                match &report.outcome {
                    ItemOutcome::Failed(error) => {
                        network_errors.push(json!({"item": item, "code": error.error.code()}));
                    }
                    ItemOutcome::NotSent(reason) => {
                        network_errors.push(json!({"item": item, "code": reason}));
                    }
                    _ => {}
                }
                if let Some(it) = &report.visualizer {
                    visualizers.push(json!({"item": item, "template": it.template, "data": it.data, "options": it.options}));
                }
                items.push(item);
            }
            _ => {}
        }
    }
    let scopes = &ran.outcome.scopes;
    json!({
        "requests": requests.iter().map(request).collect::<Vec<_>>(),
        "items": items,
        "tests": tests,
        "console": console,
        "scriptErrors": script_errors,
        "networkErrors": network_errors,
        "visualizers": visualizers,
        "environment": variables(&scopes.environment),
        "globals": variables(&scopes.globals),
        "collection": variables(&scopes.collection),
    })
}

fn failure(error: &ScriptError) -> Value {
    json!({"name": error.name, "message": error.message})
}

fn level_name(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Log => "log",
        LogLevel::Info => "info",
        LogLevel::Warn => "warn",
        LogLevel::Error => "error",
        LogLevel::Debug => "debug",
    }
}

fn variables(scope: &Scope) -> Vec<Value> {
    let one = |variable: &Variable| {
        let mut shown = json!({"key": variable.key, "value": variable.value});
        if variable.disabled {
            shown["disabled"] = json!(true);
        }
        shown
    };
    scope.values.iter().map(one).collect()
}

const HIDDEN: &str = "__BOUNDARY__";

/// Drops parts that are random or carry a program's name.
fn request(sent: &Recorded) -> Value {
    let kind = sent.header("content-type").unwrap_or_default();
    let boundary = kind
        .split_once("boundary=")
        .map(|(_, rest)| rest.split(';').next().unwrap_or(rest).trim_matches('"'))
        .filter(|boundary| !boundary.is_empty());
    let hide = |text: &str| boundary.map_or(text.to_owned(), |it| text.replace(it, HIDDEN));
    let is_shown = |name: &str, value: &str| match name.to_ascii_lowercase().as_str() {
        "user-agent" => !value.starts_with("s1post/"),
        "content-length" => boundary.is_none(),
        "x-random" => false,
        _ => true,
    };
    let headers: Vec<_> = sent
        .headers
        .iter()
        .filter(|(name, value)| is_shown(name, value))
        .map(|(name, value)| json!([name, hide(value)]))
        .collect();
    let body = match std::str::from_utf8(&sent.body) {
        Ok(text) => json!(hide(text)),
        Err(_) => json!({"base64": STANDARD.encode(hide_in_bytes(&sent.body, boundary))}),
    };
    json!({"line": sent.line, "headers": headers, "body": body})
}

fn hide_in_bytes(mut bytes: &[u8], boundary: Option<&str>) -> Vec<u8> {
    let mut out = vec![];
    while let Some((first, rest)) = bytes.split_first() {
        if let Some(after) = boundary.and_then(|it| bytes.strip_prefix(it.as_bytes())) {
            out.extend(HIDDEN.as_bytes());
            bytes = after;
        } else {
            out.push(*first);
            bytes = rest;
        }
    }
    out
}

/// The port written in the fixture, since the server gets another port on every run.
const PORT: &str = "4242";

/// Only replaces a port that stands alone, not one inside a longer number.
pub fn without_port(text: &str, port: &str) -> String {
    let is_digit = |letter: Option<char>| letter.is_some_and(|it| it.is_ascii_digit());
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, _) in text.match_indices(port) {
        let end = at + port.len();
        if !is_digit(text[..at].chars().next_back()) && !is_digit(text[end..].chars().next()) {
            out.push_str(&text[from..at]);
            out.push_str(PORT);
            from = end;
        }
    }
    out + &text[from..]
}
