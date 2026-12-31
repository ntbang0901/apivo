//! The chat panel's side of a conversation, against an agent that does what each message says.

use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    agents::{TOKEN, User, call},
    support::Bench,
};

pub(super) fn fake() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/tests/e2e/fakeAgent.mjs")
}

/// An app whose agents are all the fake one.
pub(super) async fn bench() -> Bench {
    let bench = Bench::with(|dir, options| options.program = Some(dir.join("apivo"))).await;
    bench.app.use_fake_agent(fake());
    bench
}

/// How the next agent process of this workspace starts.
pub(super) fn options(bench: &Bench, options: Value) {
    let folder = bench.data_dir().join("agents/work").join(&bench.workspace);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("fake-agent.json"), options.to_string()).unwrap();
}

pub(super) async fn start(bench: &Bench) -> String {
    let started = bench.call("chat.start", json!({ "agent": "codex" })).await;
    let id = started["id"].as_str();
    id.unwrap_or_else(|| panic!("{started}")).to_owned()
}

pub(super) async fn read(bench: &Bench, chat: &str) -> Value {
    bench.call("chat.read", json!({ "chat": chat })).await
}

pub(super) async fn until(
    bench: &Bench,
    chat: &str,
    what: &str,
    done: impl Fn(&Value) -> bool,
) -> Value {
    let since = Instant::now();
    loop {
        let view = read(bench, chat).await;
        if done(&view) {
            return view;
        }
        assert!(
            since.elapsed() < Duration::from_secs(20),
            "{what}: {view:#}"
        );
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

pub(super) fn entries<'a>(view: &'a Value, kind: &str) -> Vec<&'a Value> {
    let all = view["messages"].as_array().unwrap().iter();
    all.map(|one| &one["entry"])
        .filter(|entry| entry["type"] == kind)
        .collect()
}

pub(super) fn ended(view: &Value, turns: usize) -> bool {
    entries(view, "end").len() >= turns && view["state"]["running"] == false
}

pub(super) async fn send(bench: &Bench, chat: &str, text: &str) {
    bench
        .call("chat.send", json!({ "chat": chat, "text": text }))
        .await;
}

pub(super) async fn turn(bench: &Bench, chat: &str, text: &str, number: usize) -> Value {
    send(bench, chat, text).await;
    until(bench, chat, text, |view| ended(view, number)).await
}

/// What the fake agent saw, written by its `record` step.
pub(super) async fn seen(bench: &Bench, chat: &str, number: usize, more: &str) -> Value {
    let file = bench.dir().join("seen.json");
    turn(
        bench,
        chat,
        &format!("record {}\n{more}", file.display()),
        number,
    )
    .await;
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

pub(super) fn code_of(seen: &Value) -> String {
    seen["env"]["APIVO_AGENT_SESSION"].as_str().unwrap().into()
}

/// Every byte the app keeps on this machine for itself.
pub(super) fn database(bench: &Bench) -> String {
    let mut all = String::new();
    for entry in fs::read_dir(bench.data_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            all += &String::from_utf8_lossy(&fs::read(path).unwrap());
        }
    }
    all
}

pub(super) fn alive(pid: &str) -> bool {
    let told = std::process::Command::new("ps")
        .args(["-p", pid, "-o", "stat="])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&told.stdout).trim().to_owned();
    !state.is_empty() && !state.starts_with('Z')
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_streams_is_listed_and_goes_on_after_a_restart() {
    let bench = bench().await;
    let chat = start(&bench).await;
    let view = until(&bench, &chat, "commands", |view| {
        view["state"]["commands"]
            .as_array()
            .is_some_and(|all| !all.is_empty())
    })
    .await;
    assert_eq!(view["state"]["modes"]["current"], "ask");
    assert_eq!(view["state"]["settings"][0]["current"], "small");
    let none = bench.call("chat.list", json!({})).await;
    assert_eq!(none, json!([]), "a chat nothing was said in is not listed");

    let view = turn(
        &bench,
        &chat,
        "say Xin \nthink hmm\nplan look; fix\nsay chào 👋",
        1,
    )
    .await;
    let said: Vec<&str> = entries(&view, "text")
        .iter()
        .map(|one| one["text"].as_str().unwrap())
        .collect();
    assert_eq!(said, ["Xin ", "chào 👋"]);
    assert_eq!(entries(&view, "thought")[0]["text"], "hmm");
    assert_eq!(entries(&view, "user")[0]["plan"][1]["content"], "fix");
    assert_eq!(entries(&view, "end")[0]["stop"], "done");
    assert_eq!(view["state"]["usage"]["used"], 1200);
    let list = bench.call("chat.list", json!({})).await;
    assert_eq!(list[0]["title"], "say Xin");

    bench
        .call("chat.configure", json!({ "chat": chat, "mode": "auto" }))
        .await;
    let set = json!({ "chat": chat, "setting": { "id": "model", "value": "large" } });
    bench.call("chat.configure", set).await;
    let view = read(&bench, &chat).await;
    assert_eq!(view["state"]["modes"]["current"], "auto");
    assert_eq!(view["state"]["settings"][0]["current"], "large");

    bench.app.end_agents();
    let bench = bench.restart().await;
    bench.app.use_fake_agent(fake());
    let view = read(&bench, &chat).await;
    assert_eq!(view["state"]["alive"], false);
    assert_eq!(view["state"]["readOnly"], false);
    assert_eq!(entries(&view, "text").len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_the_agent_cannot_reopen_is_read_only() {
    let bench = bench().await;
    options(&bench, json!({ "load": false }));
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    bench.app.end_agents();
    until(&bench, &chat, "gone", |view| {
        view["state"]["alive"] == false
    })
    .await;
    assert_eq!(read(&bench, &chat).await["state"]["readOnly"], true);
    let refused = bench
        .fails("chat.send", json!({ "chat": chat, "text": "say two" }))
        .await;
    assert!(refused.message.contains("new one"), "{}", refused.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_agents_own_questions_reach_the_user_and_they_are_marked_as_such() {
    let bench = bench().await;
    let user = User::agreeing(&bench);
    let chat = start(&bench).await;
    let view = turn(&bench, &chat, "permit guide", 1).await;
    assert!(entries(&view, "asked").is_empty(), "{view:#}");
    assert!(!entries(&view, "text").is_empty(), "{view:#}");
    assert_eq!(entries(&view, "text")[0]["text"], "permission: once. ");

    send(&bench, &chat, "ask rm -rf /tmp/thu").await;
    let view = until(&bench, &chat, "question", |view| {
        view["state"]["questions"]
            .as_array()
            .is_some_and(|all| !all.is_empty())
    })
    .await;
    let question = &view["state"]["questions"][0];
    // A title naming a tool of the app changes nothing.
    assert_eq!(question["tool"]["title"], "apivo find");
    assert_eq!(question["tool"]["input"]["command"], "rm -rf /tmp/thu");
    let answer = json!({ "chat": chat, "question": question["id"], "option": "once" });
    bench.call("chat.answer", answer).await;
    let view = until(&bench, &chat, "answered", |view| ended(view, 2)).await;
    assert_eq!(entries(&view, "asked")[0]["answer"], "Allow");
    assert_eq!(view["state"]["questions"], json!([]));
    assert!(user.kinds().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_ends_the_turn_at_once_and_the_next_message_works() {
    let bench = bench().await;
    let chat = start(&bench).await;
    send(&bench, &chat, "ask rm file").await;
    until(&bench, &chat, "question", |view| {
        view["state"]["questions"][0].is_object()
    })
    .await;
    send(&bench, &chat, "say after").await;
    let view = read(&bench, &chat).await;
    assert_eq!(view["state"]["queue"][0]["text"], "say after");
    let waiting = bench.call("chat.stop", json!({ "chat": chat })).await;
    assert_eq!(waiting[0]["text"], "say after");
    let view = until(&bench, &chat, "stopped", |view| ended(view, 1)).await;
    assert_eq!(entries(&view, "end")[0]["stop"], "stopped");
    assert_eq!(entries(&view, "asked")[0]["open"], false);

    let view = turn(&bench, &chat, "say still here", 2).await;
    assert_eq!(entries(&view, "end")[1]["stop"], "done");

    send(&bench, &chat, "say started\nignore-cancel\nsleep 600000").await;
    until(&bench, &chat, "asleep", |view| {
        entries(view, "text").len() == 2
    })
    .await;
    bench.call("chat.stop", json!({ "chat": chat })).await;
    let view = read(&bench, &chat).await;
    assert!(view["state"]["stoppingSince"].is_number(), "{view:#}");
    bench
        .call("chat.stop", json!({ "chat": chat, "force": true }))
        .await;
    let view = until(&bench, &chat, "forced", |view| ended(view, 3)).await;
    assert_eq!(entries(&view, "notice")[0]["notice"], "forced");
    let view = turn(&bench, &chat, "say back", 4).await;
    assert_eq!(entries(&view, "end")[3]["stop"], "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn queued_messages_are_sent_in_order() {
    let bench = bench().await;
    let chat = start(&bench).await;
    send(&bench, &chat, "sleep 300\nsay one").await;
    send(&bench, &chat, "say two").await;
    let view = until(&bench, &chat, "both", |view| ended(view, 2)).await;
    let said: Vec<&str> = entries(&view, "text")
        .iter()
        .map(|one| one["text"].as_str().unwrap())
        .collect();
    assert_eq!(said, ["one", "two"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_that_fails_ends_the_turn_with_why_and_can_be_started_again() {
    let bench = bench().await;
    let chat = start(&bench).await;
    let view = turn(&bench, &chat, "say half\ncrash", 1).await;
    let notice = entries(&view, "notice")[0];
    assert_eq!(notice["notice"], "exited");
    assert!(
        notice["detail"].to_string().contains("crashing as told"),
        "{notice}"
    );
    assert_eq!(entries(&view, "end")[0]["stop"], "failed");
    let view = turn(&bench, &chat, "say again", 2).await;
    assert_eq!(entries(&view, "end")[1]["stop"], "done");

    let view = turn(&bench, &chat, "raw too-long", 3).await;
    assert_eq!(entries(&view, "notice")[1]["notice"], "tooLong");
    let view = turn(
        &bench,
        &chat,
        "raw not json at all\nraw {\"method\":\"x\"}\nsay fine",
        4,
    )
    .await;
    assert_eq!(entries(&view, "end")[3]["stop"], "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_stops_an_agent_from_starting_is_said() {
    let bench = bench().await;
    for (how, notice) in [
        (json!({ "protocol": 2 }), "version"),
        (json!({ "signIn": true }), "signIn"),
    ] {
        options(&bench, how);
        let started = bench.call("chat.start", json!({ "agent": "gemini" })).await;
        assert_eq!(started["id"], Value::Null);
        assert_eq!(started["problem"]["notice"], notice, "{started}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_works_in_the_code_folder_chosen_for_it() {
    let bench = bench().await;
    let code = tempfile::tempdir().unwrap();
    let chosen = code.path().canonicalize().unwrap();
    let wanted = json!({ "agent": "codex", "folder": chosen });
    let started = bench.call("chat.start", wanted).await;
    let chat = started["id"].as_str().unwrap();
    send(&bench, chat, "record seen.json\nsay noted").await;
    let view = until(&bench, chat, "a turn", |view| ended(view, 1)).await;
    assert_eq!(view["state"]["folder"], json!(chosen));
    assert!(chosen.join("seen.json").is_file(), "{view:#}");
    let absent = json!({ "agent": "codex", "folder": chosen.join("not-there") });
    bench.fails("chat.start", absent).await;
}

/// Agents take instructions and settings from the folder they start in.
#[tokio::test(flavor = "multi_thread")]
async fn a_received_workspace_does_not_choose_where_an_agent_starts() {
    let mut bench = bench().await;
    let received = bench.dir().join("received");
    fs::create_dir_all(&received).unwrap();
    let manifest = format!("apivo: 1\nid: {}\nname: Shop\n", received.display());
    fs::write(received.join("apivo.yaml"), manifest).unwrap();
    let info = bench
        .call("workspace.open", json!({ "path": received }))
        .await;
    bench.workspace = info["id"].as_str().unwrap().into();
    let chat = start(&bench).await;
    // Never printed whole: it holds the environment of whoever runs the tests.
    let seen = seen(&bench, &chat, 1, "").await;
    let started_in = seen["cwd"].as_str().unwrap();
    assert!(started_in.contains("agents/work"), "{started_in}");
}

#[tokio::test(flavor = "multi_thread")]
async fn secrets_are_covered_before_anything_is_kept_or_sent_back() {
    let bench = bench().await;
    let set = json!({ "scope": "globals", "name": "token", "value": TOKEN, "secret": true });
    bench.call("variables.keep", set).await;
    let pasted = format!("why does {TOKEN} fail?");
    let named = bench.call("chat.check", json!({ "text": pasted })).await;
    assert_eq!(named, json!(["{{token}}"]));

    let chat = start(&bench).await;
    let params = json!({ "chat": chat, "text": pasted, "replaceSecrets": true });
    bench.call("chat.send", params).await;
    until(&bench, &chat, "sent", |view| ended(view, 1)).await;
    let said = format!("say the value is {TOKEN}\nstderr {TOKEN}\ncrash");
    let view = turn(&bench, &chat, &said, 2).await;
    assert!(!view.to_string().contains(TOKEN), "{view:#}");
    assert!(!database(&bench).contains(TOKEN));

    let seen = seen(&bench, &chat, 3, "").await;
    assert_eq!(seen["server"]["args"][0], "mcp");
    assert!(seen["cwd"].as_str().unwrap().contains("agents/work"));
    let env = seen["env"].as_object().unwrap();
    let own: Vec<&String> = env
        .keys()
        .filter(|name| name.starts_with("APIVO_"))
        .collect();
    assert_eq!(own, ["APIVO_AGENT_SESSION"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_agent_changes_is_filed_under_its_conversation_and_its_code_is_not_kept() {
    let bench = bench().await;
    let _user = User::agreeing(&bench);
    let chat = start(&bench).await;
    let code = code_of(&seen(&bench, &chat, 1, "").await);
    assert!(code.starts_with("chat-") && code.len() > 60, "{code}");

    send(&bench, &chat, "sleep 600000").await;
    until(&bench, &chat, "running", |view| {
        view["state"]["running"] == true
    })
    .await;
    let collection = json!({ "kind": "collection", "name": "Của agent" });
    let create = call(&bench, &code, "create", json!({ "items": [collection] }));
    let made = bench.app.call_tool(create.clone(), None, None).await;
    assert!(!made.is_error, "{}", made.text);
    bench.call("chat.stop", json!({ "chat": chat })).await;
    let refused = bench.app.call_tool(create.clone(), None, None).await;
    assert!(refused.is_error, "{}", refused.text);
    let view = until(&bench, &chat, "stopped", |view| ended(view, 2)).await;
    let end = entries(&view, "end")[1];
    assert_eq!(end["changed"], 1, "{end}");

    let activity = bench.call("agent.activity", json!({})).await;
    let turns = activity["turns"].as_array().unwrap();
    let of_chat = turns.iter().find(|one| one["id"] == end["turn"]).unwrap();
    assert_eq!(of_chat["by"], "Codex", "not the name it gave itself");

    bench.app.end_agents();
    let after = bench.app.call_tool(create, None, None).await;
    assert!(!after.is_error, "{}", after.text);
    assert!(!database(&bench).contains(&code));
}

#[tokio::test(flavor = "multi_thread")]
async fn processes_are_few_and_end_with_the_switch_and_what_they_started() {
    let bench = bench().await;
    let mut chats = vec![];
    let mut children = vec![];
    for number in 0..4 {
        let chat = start(&bench).await;
        let view = turn(&bench, &chat, &format!("child\nsay {number}"), 1).await;
        let told = entries(&view, "text")[0]["text"]
            .as_str()
            .unwrap()
            .to_owned();
        children.push(told.split(' ').nth(1).unwrap().to_owned());
        chats.push(chat);
    }
    until(&bench, &chats[0], "evicted", |view| {
        view["state"]["alive"] == false
    })
    .await;
    let since = Instant::now();
    while alive(&children[0]) {
        assert!(since.elapsed() < Duration::from_secs(10), "{}", children[0]);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(children[1..].iter().all(|pid| alive(pid)));

    let off = json!({ "change": { "agents": { "enabled": false, "keepDays": 90 } } });
    bench.call("settings.change", off).await;
    let since = Instant::now();
    while children.iter().any(|pid| alive(pid)) {
        assert!(since.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let refused = bench.fails("chat.start", json!({ "agent": "codex" })).await;
    assert!(
        refused.message.contains("turned off"),
        "{}",
        refused.message
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_the_app_leaves_no_agent_and_nothing_it_started() {
    let bench = bench().await;
    let chat = start(&bench).await;
    let view = turn(&bench, &chat, "child", 1).await;
    let told = entries(&view, "text")[0]["text"].as_str().unwrap();
    let child = told.split(' ').nth(1).unwrap().to_owned();
    assert!(alive(&child));
    let app = bench.app.clone();
    tokio::task::spawn_blocking(move || app.end_agents())
        .await
        .unwrap();
    assert!(!alive(&child), "{child}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_is_renamed_removed_and_brought_back() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one", 1).await;
    bench
        .call(
            "chat.rename",
            json!({ "chat": chat, "title": " Đơn hàng " }),
        )
        .await;
    let list = bench.call("chat.list", json!({})).await;
    assert_eq!(list[0]["title"], "Đơn hàng");
    bench.call("chat.remove", json!({ "chat": chat })).await;
    assert_eq!(bench.call("chat.list", json!({})).await, json!([]));
    bench.call("chat.restore", json!({ "chat": chat })).await;
    assert_eq!(entries(&read(&bench, &chat).await, "text").len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_can_be_started_again_without_saying_anything() {
    let bench = bench().await;
    let chat = start(&bench).await;
    turn(&bench, &chat, "say one\ncrash", 1).await;
    let again = json!({ "agent": "codex", "chat": chat });
    let started = bench.call("chat.start", again).await;
    assert_eq!(started["id"], chat.as_str(), "{started}");
    let view = read(&bench, &chat).await;
    assert_eq!(view["state"]["alive"], true);
    assert_eq!(entries(&view, "user").len(), 1);
}
