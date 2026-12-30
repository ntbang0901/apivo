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
async fn a_message_to_an_agent_that_is_leaving_starts_it_again() {
    let bench = bench().await;
    bench.app.use_agent_idle(Duration::from_millis(300));
    options(&bench, json!({ "stubborn": true }));
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    // Idle for long enough, and slow to go: its input is closed but the process is still there.
    tokio::time::sleep(Duration::from_millis(900)).await;
    let view = turn(&bench, &chat, "say two", 2).await;
    assert_eq!(texts(&view), ["one", "two"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_given_while_the_agent_starts_is_kept() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    bench.app.end_agents();
    options(&bench, json!({ "slow": 1000 }));
    let rename = async {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let name = json!({ "chat": chat, "title": "Orders" });
        bench.call("chat.rename", name).await;
    };
    tokio::join!(send(&bench, &chat, "say two"), rename);
    let view = until(&bench, &chat, "a turn", |view| ended(view, 2)).await;
    assert_eq!(view["title"], "Orders");
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_a_start_gives_back_what_was_typed_meanwhile() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    bench.app.end_agents();
    options(&bench, json!({ "slow": 1500 }));
    let later = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        send(&bench, &chat, "say three").await;
    };
    let stop = async {
        tokio::time::sleep(Duration::from_millis(600)).await;
        let view = read(&bench, &chat).await;
        assert_eq!(view["state"]["starting"], true);
        assert_eq!(view["state"]["queue"][0]["text"], "say three");
        bench.call("chat.stop", json!({ "chat": chat })).await
    };
    let (_, _, waiting) = tokio::join!(send(&bench, &chat, "say two"), later, stop);
    assert_eq!(waiting[0]["text"], "say three", "{waiting}");
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let view = read(&bench, &chat).await;
    assert_eq!(entries(&view, "user").len(), 2, "{view:#}");
    assert_eq!(texts(&view), ["one"]);
    assert_eq!(entries(&view, "end")[1]["stop"], "stopped");
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_waiting_when_the_agent_dies_are_given_back_once() {
    let bench = bench().await;
    let chat = start(&bench).await;
    send(&bench, &chat, "sleep 400\ncrash").await;
    let item = json!({ "kind": "request", "id": "r1", "name": "Đơn hàng" });
    let next = json!({ "chat": chat, "text": "say two", "items": [item] });
    bench.call("chat.send", next).await;
    let view = until(&bench, &chat, "the crash", |view| ended(view, 1)).await;
    assert_eq!(view["state"]["queue"][0]["text"], "say two", "{view:#}");
    let waiting = bench.call("chat.stop", json!({ "chat": chat })).await;
    assert_eq!(waiting[0]["text"], "say two");
    assert_eq!(waiting[0]["items"], json!([item]));
    let again = bench.call("chat.stop", json!({ "chat": chat })).await;
    assert_eq!(again, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_queued_right_after_stop_is_not_left_waiting() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say ready", 1).await;
    for round in 0..15 {
        let stop = async {
            until(&bench, &chat, "running", |view| {
                view["state"]["running"] == true
            })
            .await;
            tokio::time::sleep(Duration::from_millis(round % 5)).await;
            bench.call("chat.stop", json!({ "chat": chat })).await;
            send(&bench, &chat, &format!("say after {round}")).await;
        };
        tokio::join!(send(&bench, &chat, "sleep 60000"), stop);
        let said = format!("after {round}");
        until(&bench, &chat, &said, |view| {
            texts(view).contains(&said.as_str()) && view["state"]["running"] == false
        })
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_started_for_a_place_that_closed_does_not_stay() {
    let bench = bench().await;
    options(
        &bench,
        json!({ "slow": 800, "pids": bench.dir().join("pids") }),
    );
    let close = async {
        tokio::time::sleep(Duration::from_millis(400)).await;
        bench.call("workspace.close", json!({})).await;
    };
    let (started, ()) = tokio::join!(
        bench.app.call(
            Some(&bench.workspace),
            "chat.start",
            json!({ "agent": "codex" })
        ),
        close
    );
    assert!(started.unwrap()["id"].is_null());
    all_gone(&bench).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_starting_when_agents_are_turned_off_or_the_chat_is_removed_does_not_stay() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    bench.app.end_agents();
    options(
        &bench,
        json!({ "slow": 800, "pids": bench.dir().join("pids") }),
    );
    let again = json!({ "agent": "codex", "chat": chat });
    let begin = bench
        .app
        .call(Some(&bench.workspace), "chat.start", again.clone());
    let remove = async {
        tokio::time::sleep(Duration::from_millis(400)).await;
        bench.call("chat.remove", json!({ "chat": chat })).await;
    };
    let (started, ()) = tokio::join!(begin, remove);
    assert!(started.unwrap()["id"].is_null());
    all_gone(&bench).await;

    bench.call("chat.restore", json!({ "chat": chat })).await;
    let begin = bench.app.call(Some(&bench.workspace), "chat.start", again);
    let turn_off = async {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let off = json!({ "change": { "agents": { "enabled": false, "keepDays": 90 } } });
        bench.call("settings.change", off).await;
    };
    let (started, ()) = tokio::join!(begin, turn_off);
    assert!(started.unwrap()["id"].is_null());
    all_gone(&bench).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_passing_error_when_reopening_does_not_end_the_conversation_for_good() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    bench.app.end_agents();
    options(&bench, json!({ "loadError": -32603 }));
    let view = turn(&bench, &chat, "say two", 2).await;
    assert_eq!(entries(&view, "notice")[0]["notice"], "refused", "{view:#}");
    assert_eq!(view["state"]["readOnly"], false);
    options(&bench, json!({}));
    let view = turn(&bench, &chat, "say three", 3).await;
    assert_eq!(texts(&view), ["one", "three"]);

    bench.app.end_agents();
    options(&bench, json!({ "loadError": -32002 }));
    let view = turn(&bench, &chat, "say four", 4).await;
    assert_eq!(entries(&view, "notice")[1]["notice"], "gone", "{view:#}");
    assert_eq!(view["state"]["readOnly"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_shown_as_under_way_once_the_agent_or_the_app_died() {
    let bench = bench().await;
    let chat = start(&bench).await;
    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "z", "title": "Look",
        "status": "in_progress" });
    let began = update(&call);
    let view = turn(&bench, &chat, &format!("{began}\ncrash"), 1).await;
    assert_eq!(entries(&view, "tool")[0]["call"]["status"], "failed");

    send(&bench, &chat, &format!("{began}\nask rm file")).await;
    until(&bench, &chat, "question", |view| {
        entries(view, "asked").len() == 1
    })
    .await;
    // As after a crash: nothing got the chance to end the turn.
    let bench = bench.restart().await;
    let view = read(&bench, &chat).await;
    assert_eq!(entries(&view, "tool")[1]["call"]["status"], "failed");
    assert_eq!(entries(&view, "asked")[0]["open"], false);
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

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_goes_on_with_the_right_session_after_messages_sent_together() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    bench.app.end_agents();
    let all = ["say two", "say three", "say four"].map(|text| send(&bench, &chat, text));
    futures_util::future::join_all(all).await;
    let view = until(&bench, &chat, "all", |view| ended(view, 4)).await;
    assert_eq!(texts(&view).len(), 4, "{view:#}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_of_an_agent_that_died_is_closed() {
    let bench = bench().await;
    options(&bench, json!({ "pids": bench.dir().join("pids") }));
    let chat = start(&bench).await;
    send(&bench, &chat, "ask rm file").await;
    until(&bench, &chat, "question", |view| {
        view["state"]["questions"][0].is_object()
    })
    .await;
    let killed = std::process::Command::new("kill")
        .args(["-9", &pids(&bench)[0]])
        .status();
    assert!(killed.unwrap().success());
    let view = until(&bench, &chat, "the end", |view| ended(view, 1)).await;
    assert_eq!(entries(&view, "asked")[0]["open"], false);
    assert_eq!(view["state"]["questions"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn how_a_call_went_is_not_made_up_when_the_agent_never_said() {
    let bench = bench().await;
    let chat = start(&bench).await;
    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "z", "title": "Look" });
    send(&bench, &chat, &format!("{}\nsleep 600", update(&call))).await;
    let view = until(&bench, &chat, "the call", |view| {
        entries(view, "tool").len() == 1
    })
    .await;
    assert_eq!(entries(&view, "tool")[0]["call"]["status"], "pending");
    let view = until(&bench, &chat, "the end", |view| ended(view, 1)).await;
    let told = entries(&view, "tool")[0]["call"].as_object().unwrap();
    assert!(!told.contains_key("status"), "{told:?}");
    // What was not told is left out: the interface would show `null` as a value.
    assert!(!told.values().any(Value::is_null), "{told:?}");
}
