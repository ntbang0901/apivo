//! The chat when things go wrong at the same time: a process on its way out, a slow start, a crash.

use std::{
    fs,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    agents::{TOKEN, User, call, change, parsed},
    chat::{alive, bench, code_of, ended, entries, options, read, seen, send, start, turn, until},
    support::{Bench, heard},
};
use apivo_service::AppEvent;

/// A message about the conversation, as an agent writes it.
fn update(update: &Value) -> String {
    let params = json!({ "sessionId": "s", "update": update });
    format!(
        "raw {}",
        json!({ "method": "session/update", "params": params })
    )
}

fn texts(view: &Value) -> Vec<&str> {
    let all = entries(view, "text");
    all.iter()
        .map(|one| one["text"].as_str().unwrap())
        .collect()
}

/// Every agent process started so far, once the next one had time to start.
fn pids(bench: &Bench) -> Vec<String> {
    let list = fs::read_to_string(bench.dir().join("pids")).unwrap_or_default();
    list.lines().map(str::to_owned).collect()
}

async fn all_gone(bench: &Bench) {
    let since = Instant::now();
    while pids(bench).is_empty() || pids(bench).iter().any(|pid| alive(pid)) {
        assert!(
            since.elapsed() < Duration::from_secs(12),
            "{:?}",
            pids(bench)
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_item_changed_twice_in_a_turn_counts_once() {
    let bench = bench().await;
    let _user = User::agreeing(&bench);
    let doc = json!({ "kind": "collection", "name": "Shop" });
    let id = bench.add(None, doc).await;
    let chat = start(&bench).await;
    let code = code_of(&seen(&bench, &chat, 1, "").await);
    send(&bench, &chat, "sleep 600000").await;
    until(&bench, &chat, "running", |view| {
        view["state"]["running"] == true
    })
    .await;
    for name in ["First", "Second"] {
        let tool = async |tool: &str, args: Value| {
            let call = call(&bench, &code, tool, args);
            let done = bench.app.call_tool(call, None, None).await;
            assert!(!done.is_error, "{}", done.text);
            parsed(&done.text)
        };
        let found = tool("read", json!({ "ids": [id] })).await;
        let revision = found["items"][0]["revision"].as_str().unwrap();
        tool("edit", change(&id, revision, "/name", json!(name))).await;
    }
    bench.call("chat.stop", json!({ "chat": chat })).await;
    let view = until(&bench, &chat, "stopped", |view| ended(view, 2)).await;
    assert_eq!(bench.node(&id).await["name"], "Second");
    assert_eq!(entries(&view, "end")[1]["changed"], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_huge_result_is_kept_only_in_part() {
    let bench = bench().await;
    let chat = start(&bench).await;
    let long = "ữ".repeat(400_000);
    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "z", "title": "Look",
        "status": "completed", "rawInput": { "query": "orders" }, "rawOutput": { "body": long },
        "content": [{ "type": "content", "content": { "type": "text", "text": long } }] });
    let view = turn(&bench, &chat, &update(&call), 1).await;
    let kept = entries(&view, "tool")[0]["call"].to_string();
    assert!(kept.len() < 200_000, "{}", kept.len());
    assert!(kept.contains("ữữữ") && kept.contains("orders"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_an_agent_prints_outside_the_protocol_is_not_logged() {
    let bench = bench().await;
    let set = json!({ "scope": "globals", "name": "token", "value": TOKEN, "secret": true });
    bench.call("variables.keep", set).await;
    let chat = start(&bench).await;
    let odd = json!({ "method": "session/update",
        "params": { "sessionId": "s", "update": { "sessionUpdate": TOKEN } } });
    let said = format!("raw debug {TOKEN}\nraw {odd}\nraw {{\"method\":\"{TOKEN}\"}}\nsay ok");
    turn(&bench, &chat, &said, 1).await;
    let log = fs::read_to_string(bench.app.diary().file()).unwrap_or_default();
    assert!(log.contains("not a message"), "{log}");
    assert!(!log.contains(TOKEN), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_outside_agent_cannot_pose_as_a_conversation() {
    let bench = bench().await;
    let chat = start(&bench).await;
    let mut events = bench.app.events();
    let outside = call(&bench, &format!("chat:{chat}:1"), "find", json!({}));
    let app = bench.app.clone();
    let calling = tokio::spawn(async move { app.call_tool(outside, None, None).await });
    let AppEvent::Asked { ask } =
        heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await
    else {
        panic!()
    };
    assert_eq!(ask.chat, None);
    calling.abort();
}
