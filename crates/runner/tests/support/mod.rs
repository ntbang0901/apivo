//! Chạy một collection thật với một server thật, rồi giữ lại mọi sự kiện để kiểm tra.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use s1post_core::{Scope, value_to_text};
use s1post_model::Collection;
use s1post_runner::{
    Event, FileAccess, ItemReport, Listener, RunOptions, RunOutcome, Runner, RunnerConfig,
};
use s1post_script::TestStatus;
use s1post_testkit::Server;
use serde_json::{Value, json};

#[derive(Default)]
struct Recorder(Mutex<Vec<Event>>);

impl Listener for Recorder {
    fn on(&self, event: &Event) {
        self.0.lock().unwrap().push(event.clone());
    }
}

pub struct Ran {
    pub outcome: RunOutcome,
    pub events: Vec<Event>,
}

impl Ran {
    fn pick<'a, T>(&'a self, choose: impl FnMut(&'a Event) -> Option<T>) -> Vec<T> {
        self.events.iter().filter_map(choose).collect()
    }

    pub fn reports(&self) -> Vec<&Arc<ItemReport>> {
        self.pick(|event| match event {
            Event::ItemFinished(report) => Some(report),
            _ => None,
        })
    }

    /// Tên các request đã chạy, theo thứ tự.
    pub fn names(&self) -> Vec<&str> {
        self.pick(|event| match event {
            Event::ItemFinished(report) => Some(report.item.name.as_str()),
            _ => None,
        })
    }

    /// Các dòng console, mỗi dòng nối các giá trị bằng dấu cách.
    pub fn console(&self) -> Vec<String> {
        self.pick(|event| match event {
            Event::Console { values, .. } => {
                let texts: Vec<_> = values.iter().map(value_to_text).collect();
                Some(texts.join(" "))
            }
            _ => None,
        })
    }

    pub fn warnings(&self) -> Vec<&str> {
        self.pick(|event| match event {
            Event::Warning { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }

    /// Tên và kết quả của mọi test: `+` đạt, `-` hỏng, `o` bỏ qua.
    pub fn tests(&self) -> Vec<String> {
        let reports = self.reports();
        let tests = reports.iter().flat_map(|report| &report.tests);
        tests
            .map(|test| {
                let mark = match test.result.status {
                    TestStatus::Passed => '+',
                    TestStatus::Failed(_) => '-',
                    TestStatus::Skipped => 'o',
                };
                format!("{mark}{}", test.result.name)
            })
            .collect()
    }

    pub fn script_errors(&self) -> Vec<String> {
        let reports = self.reports();
        let errors = reports.iter().flat_map(|report| &report.script_errors);
        errors
            .map(|failure| format!("{}: {}", failure.owner, failure.error))
            .collect()
    }
}

/// Một request. `extra` thêm hoặc đè các khóa của item, ví dụ `event`.
pub fn item(name: &str, request: Value, events: Value) -> Value {
    json!({"name": name, "request": request, "event": events})
}

pub fn get(name: &str, path: &str) -> Value {
    item(
        name,
        json!({"method": "GET", "url": format!("{{{{base}}}}{path}")}),
        json!([]),
    )
}

pub fn before(source: &str) -> Value {
    json!({"listen": "prerequest", "script": {"exec": source.lines().collect::<Vec<_>>()}})
}

pub fn after(source: &str) -> Value {
    json!({"listen": "test", "script": {"exec": source.lines().collect::<Vec<_>>()}})
}

/// Request GET kèm script.
pub fn scripted(name: &str, path: &str, events: &[Value]) -> Value {
    let mut item = get(name, path);
    item["event"] = events.into();
    item
}

pub fn collection(items: &[Value]) -> Value {
    json!({"info": {"name": "C"}, "item": items})
}

pub fn config() -> RunnerConfig {
    RunnerConfig::new(FileAccess::new(std::env::temp_dir()))
}

/// Biến `{{base}}` là địa chỉ của server.
pub fn options(server: &Server) -> RunOptions {
    RunOptions {
        environment: [("base", server.url(""))].into_iter().collect::<Scope>(),
        ..RunOptions::default()
    }
}

pub async fn run(server: &Server, collection: Value) -> Ran {
    run_with(config(), collection, options(server)).await
}

pub async fn run_with(config: RunnerConfig, collection: Value, options: RunOptions) -> Ran {
    let recorder = Arc::new(Recorder::default());
    let collection = Collection::from_value(&collection).unwrap();
    let runner = Runner::new(config).unwrap();
    let outcome = runner
        .run(&collection, options, recorder.clone())
        .await
        .unwrap();
    let events = std::mem::take(&mut *recorder.0.lock().unwrap());
    Ran { outcome, events }
}

pub fn text(ran: &Ran, scope: &str, key: &str) -> String {
    let scopes = &ran.outcome.scopes;
    let scope = match scope {
        "environment" => &scopes.environment,
        "globals" => &scopes.globals,
        "collection" => &scopes.collection,
        _ => &scopes.local,
    };
    scope.get(key).map(value_to_text).unwrap_or_default()
}
