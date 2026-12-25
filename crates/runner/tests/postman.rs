//! So cả lần chạy với Postman: request trên dây, test, console, lỗi và biến. Cách sinh lại dữ liệu: xem đầu file
//! tests/fixtures/generate.mjs.

mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_core::{Scope, Variable};
use s1post_model::{RowFormat, Settings, parse_rows, parse_scope};
use s1post_runner::{Event, FileAccess, ItemOutcome, Limits, RunOptions, RunnerConfig};
use s1post_script::{LogLevel, ScriptError, TestStatus};
use s1post_testkit::{Recorded, Server};
use serde_json::{Value, json};
use support::Ran;

/// Cổng ghi trong fixture, vì mỗi lần chạy server được cấp một cổng khác.
const PORT: &str = "4242";

fn scope(values: &Value) -> Scope {
    parse_scope(json!({ "values": values }).to_string().as_bytes()).unwrap()
}

fn options(case: &Value) -> RunOptions {
    let data = match &case["data"] {
        Value::Null => vec![],
        rows => parse_rows(rows.to_string().as_bytes(), RowFormat::Json).unwrap(),
    };
    RunOptions {
        environment: scope(&case["environment"]),
        globals: scope(&case["globals"]),
        data,
        iterations: case["iterations"].as_u64().map(|count| count as u32),
        settings: Settings(case["settings"].as_object().cloned().unwrap_or_default()),
        stop_on_failure: case["stopOnFailure"] == true,
        limits: Limits {
            request: Some(Duration::from_secs(10)),
            script: Some(Duration::from_secs(5)),
            total: None,
        },
        ..RunOptions::default()
    }
}

async fn run(case: &Value) -> Value {
    let server = Server::with_replies(&case["replies"]);
    let port = server.host().rsplit(':').next().unwrap().to_owned();
    let case: Value = serde_json::from_str(&case.to_string().replace(PORT, &port)).unwrap();
    let folder = tempfile::tempdir().unwrap();
    for (name, content) in case["files"].as_object().into_iter().flatten() {
        fs::write(folder.path().join(name), content.as_str().unwrap()).unwrap();
    }
    let config = RunnerConfig::new(FileAccess::new(folder.path().to_owned()));
    let ran = support::run_with(config, case["collection"].clone(), options(&case)).await;
    let actual = shown(&ran, &server.requests()).to_string();
    serde_json::from_str(&actual.replace(&port, PORT)).unwrap()
}

/// Kết quả của ta, cùng dạng với phần `expected` trong fixture.
fn shown(ran: &Ran, requests: &[Recorded]) -> Value {
    let mut console = vec![];
    let (mut items, mut tests, mut script_errors, mut network_errors) =
        (vec![], vec![], vec![], vec![]);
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

/// Bỏ những phần ngẫu nhiên hoặc mang tên của từng chương trình.
fn request(sent: &Recorded) -> Value {
    let kind = sent.header("content-type").unwrap_or_default();
    let boundary = kind
        .split_once("boundary=")
        .map(|(_, rest)| rest.split(';').next().unwrap_or(rest).trim_matches('"'));
    let hide = |text: &str| boundary.map_or(text.to_owned(), |it| text.replace(it, "__BOUNDARY__"));
    let kept = sent.headers.iter().filter(|(name, _)| {
        let name = name.to_ascii_lowercase();
        name != "user-agent" && !(boundary.is_some() && name == "content-length")
    });
    let headers: Vec<_> = kept
        .map(|(name, value)| json!([name, hide(value)]))
        .collect();
    let body = match std::str::from_utf8(&sent.body) {
        Ok(text) => json!(hide(text)),
        Err(_) => json!({"base64": STANDARD.encode(&sent.body)}),
    };
    json!({"line": sent.line, "headers": headers, "body": body})
}

/// Những chỗ khác nhau trong một file fixture.
async fn differences(file: &Path) -> Vec<String> {
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert!(!cases.is_empty());
    let mut found = vec![];
    for case in &cases {
        let actual = run(case).await;
        let mut places = vec![];
        compare("", &case["expected"], &actual, &mut places);
        found.extend(
            places
                .iter()
                .map(|place| format!("{}: {place}", case["name"])),
        );
    }
    found
}

/// Đi tới tận chỗ khác nhau nhỏ nhất, để không phải tự dò trong hai khối JSON dài.
fn compare(path: &str, postman: &Value, ours: &Value, found: &mut Vec<String>) {
    match (postman, ours) {
        (Value::Array(theirs), Value::Array(mine)) if theirs.len() == mine.len() => {
            for (at, (theirs, mine)) in theirs.iter().zip(mine).enumerate() {
                compare(&format!("{path}[{at}]"), theirs, mine, found);
            }
        }
        (Value::Object(theirs), Value::Object(mine))
            if theirs.len() == mine.len() && theirs.keys().all(|key| mine.contains_key(key)) =>
        {
            for (key, value) in theirs {
                compare(&format!("{path}.{key}"), value, &mine[key], found);
            }
        }
        _ if postman != ours => {
            found.push(format!("{path}\n  Postman: {postman}\n  ta:      {ours}"));
        }
        _ => {}
    }
}

/// S1POST_CASES là một file cùng dạng với các file trong expected/, hoặc thư mục chứa nhiều file như vậy. Dùng khi
/// đang viết một nhóm mới và cho các ca do random.mjs sinh ra.
#[tokio::test]
#[ignore = "cần S1POST_CASES"]
async fn cases_from_the_environment() {
    let path = std::env::var_os("S1POST_CASES").expect("chưa đặt S1POST_CASES");
    let path = PathBuf::from(path);
    let files = match fs::read_dir(&path) {
        Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
        Err(_) => vec![path],
    };
    let mut found = vec![];
    for file in &files {
        found.extend(differences(file).await);
    }
    assert!(
        found.is_empty(),
        "{} chỗ khác Postman\n{}",
        found.len(),
        found.join("\n")
    );
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/expected")
}

macro_rules! groups {
    ($($group:ident)*) => {
        /// Tách riêng để tên nhóm không đụng tên hàm ở trên.
        mod group {
            use super::*;

            $(#[tokio::test]
            async fn $group() {
                let file = folder().join(concat!(stringify!($group), ".json"));
                let found = differences(&file).await;
                assert!(found.is_empty(), "{} chỗ khác Postman\n{}", found.len(), found.join("\n"));
            })*
        }

        #[test]
        fn every_group_is_checked() {
            let files = fs::read_dir(folder()).unwrap().map(|entry| entry.unwrap().path());
            let mut found: Vec<_> = files
                .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
                .collect();
            found.sort();
            assert_eq!(found, [$(stringify!($group)),*]);
        }
    };
}

groups! {
    variables
}
