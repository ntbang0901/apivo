//! Runs a whole collection and reads the result, as the UI does.

use std::fs;

use s1post_service::{AppEvent, Events};
use serde_json::{Value, json};

use super::{Bench, heard};

/// Runs to completion and returns the viewable result.
pub async fn run(bench: &Bench, params: Value) -> Value {
    let mut events = bench.app.events();
    let entry = bench.call("run.start", params).await;
    ended(&mut events, &entry["id"]).await;
    bench.call("run.open", json!({ "run": entry["id"] })).await
}

pub async fn ended(events: &mut Events, run: &Value) {
    let over = |event: &AppEvent| matches!(event, AppEvent::RunEnded { entry } if entry.id == *run);
    heard(events, over).await;
}

pub async fn rows(bench: &Bench, opened: &Value) -> Vec<Value> {
    let params = json!({ "run": opened["entry"]["id"], "from": 0, "limit": 1000 });
    let rows = bench.call("run.rows", params).await;
    rows.as_array().unwrap().clone()
}

pub async fn item(bench: &Bench, opened: &Value, seq: u32) -> Value {
    let params = json!({ "run": opened["entry"]["id"], "seq": seq });
    bench.call("run.item", params).await
}

pub async fn export(bench: &Bench, run: &Value, format: &str) -> String {
    let path = bench.dir().join(format!("ra.{format}"));
    let params = json!({ "run": run, "format": format, "path": path });
    bench.call("run.export", params).await;
    fs::read_to_string(path).unwrap()
}

/// All text the UI and exports show about one run.
pub async fn everything(bench: &Bench, opened: &Value) -> String {
    let mut seen = opened.to_string();
    for (seq, row) in rows(bench, opened).await.iter().enumerate() {
        let view = item(bench, opened, seq as u32).await;
        let id = json!({ "id": view["report"]["id"] });
        let text = match view["report"]["response"].is_null() {
            true => Value::Null,
            false => bench.call("response.text", id).await,
        };
        seen += &format!("{row}{view}{text}");
    }
    for format in ["json", "junit", "html", "csv", "har"] {
        seen += &export(bench, &opened["entry"]["id"], format).await;
    }
    seen
}
