//! A turn started from one of the app's buttons, held to what that button allows.

use apivo_testkit::Reply;
use serde_json::{Value, json};

use crate::{
    agents::{Shop, TOKEN, User, call, change, revision, shop_in, user_sends},
    chat::{bench, code_of, ended, seen, send, start, until},
    support::Bench,
};

/// A shop whose user has a conversation open, and what that conversation calls the app with.
struct Turn {
    shop: Shop,
    chat: String,
    code: String,
    turns: usize,
}

impl Turn {
    async fn new() -> Self {
        let shop = shop_in(bench().await).await;
        user_sends(&shop, &shop.get).await;
        let chat = start(&shop.bench).await;
        let code = code_of(&seen(&shop.bench, &chat, 1, "").await);
        Self {
            shop,
            chat,
            code,
            turns: 1,
        }
    }

    /// A message with limits, answered by an agent that says nothing and is done.
    async fn begins(&mut self, limits: Value) {
        let params = json!({ "chat": self.chat, "text": "say ready", "limits": limits });
        self.bench().call("chat.send", params).await;
        self.turns += 1;
        let turns = self.turns;
        until(self.bench(), &self.chat, "answered", |view| {
            ended(view, turns)
        })
        .await;
    }

    fn bench(&self) -> &Bench {
        &self.shop.bench
    }

    async fn call(&self, tool: &str, args: Value) -> (bool, String) {
        let call = call(self.bench(), &self.code, tool, args);
        let outcome = self.bench().app.call_tool(call, None, None).await;
        (!outcome.is_error, outcome.text)
    }

    fn received(&self) -> usize {
        self.shop.server.requests().len()
    }
}

fn limits(sends: u32, tools: &[&str]) -> Value {
    json!({ "sends": sends, "tools": tools })
}

#[tokio::test(flavor = "multi_thread")]
async fn calls_arriving_together_send_exactly_what_the_turn_may() {
    let mut turn = Turn::new().await;
    let _user = User::agreeing(turn.bench());
    turn.begins(limits(6, &["send_request"])).await;
    let before = turn.received();
    let args = json!({ "id": turn.shop.get });
    // The first one settles the question, so the others arrive together.
    let (ok, told) = turn.call("send_request", args.clone()).await;
    assert!(ok, "{told}");
    let turn = std::sync::Arc::new(turn);
    let all: Vec<_> = (0..20)
        .map(|_| {
            let (turn, args) = (turn.clone(), args.clone());
            tokio::spawn(async move { turn.call("send_request", args).await })
        })
        .collect();
    let mut sent = 1;
    for one in all {
        let (ok, told) = one.await.unwrap();
        match ok {
            true => sent += 1,
            false => assert!(told.contains("at most 6 requests"), "{told}"),
        }
    }
    assert_eq!(sent, 6);
    assert_eq!(turn.received() - before, 6);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_outside_the_turn_and_a_change_in_a_reading_turn_are_refused() {
    let mut turn = Turn::new().await;
    let _user = User::agreeing(turn.bench());
    let reading = json!({ "sends": 10, "tools": ["send_request"], "safeOnly": true });
    turn.begins(reading).await;
    let before = turn.received();

    let (ok, told) = turn.call("delete", json!({ "ids": [turn.shop.get] })).await;
    assert!(!ok && told.contains("may not use delete"), "{told}");
    let (ok, told) = turn
        .call("send_request", json!({ "id": turn.shop.post }))
        .await;
    assert!(!ok && told.contains("only reads"), "{told}");
    assert_eq!(turn.received(), before);

    // What the user types next is bound by nothing.
    turn.turns += 1;
    send(turn.bench(), &turn.chat, "say free").await;
    let turns = turn.turns;
    until(turn.bench(), &turn.chat, "free", |view| ended(view, turns)).await;
    let (ok, told) = turn
        .call("send_request", json!({ "id": turn.shop.post }))
        .await;
    assert!(ok, "{told}");

    // Allowed once by the user, it is still not for a turn that only reads.
    turn.turns += 1;
    let params = json!({ "chat": turn.chat, "text": "say again",
        "limits": { "sends": 10, "tools": ["send_request"], "safeOnly": true } });
    turn.bench().call("chat.send", params).await;
    let turns = turn.turns;
    until(turn.bench(), &turn.chat, "again", |view| ended(view, turns)).await;
    let before = turn.received();
    let (ok, told) = turn
        .call("send_request", json!({ "id": turn.shop.post }))
        .await;
    assert!(!ok && told.contains("only reads"), "{told}");
    assert_eq!(turn.received(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_does_not_fit_is_refused_whole() {
    let mut turn = Turn::new().await;
    let _user = User::agreeing(turn.bench());
    turn.begins(limits(3, &["run_tests"])).await;
    let before = turn.received();
    let args = json!({ "items": [turn.shop.collection], "iterations": 2 });
    let (ok, told) = turn.call("run_tests", args).await;
    assert!(!ok && told.contains("at most 3 requests"), "{told}");
    assert_eq!(turn.received(), before, "{told}");

    let args = json!({ "items": [turn.shop.collection] });
    let (ok, told) = turn.call("run_tests", args).await;
    assert!(ok, "{told}");
    assert_eq!(turn.received(), before + 2, "{told}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_the_agent_wrote_stays_sealed_when_it_is_run_again() {
    let mut turn = Turn::new().await;
    let _user = User::agreeing(turn.bench());
    turn.begins(limits(2, &["read", "edit", "send_request"]))
        .await;
    let id = turn.shop.get.clone();
    let (ok, told) = turn.call("send_request", json!({ "id": id })).await;
    assert!(ok, "{told}");
    let sent: Value = serde_json::from_str(told.lines().next().unwrap()).unwrap();

    let script = format!(
        "pm.test('token unread', () => pm.expect(String(pm.variables.get('token'))).to.not.include('{TOKEN}'));\n\
         pm.sendRequest(pm.variables.replaceIn('{{{{base}}}}/extra'), (error) => {{\n\
         pm.test('nothing leaves', () => pm.expect(error).to.not.eql(null));\n\
         }});"
    );
    let revision = revision(turn.bench(), &id).await;
    let scripts = json!({ "afterResponse": script });
    let edit = change(&id, &revision, "/scripts", scripts);
    let (ok, told) = turn.call("edit", edit).await;
    assert!(ok, "{told}");
    let before = turn.received();

    let rerun = json!({ "id": id, "rerun": sent["id"] });
    let (ok, told) = turn.call("send_request", rerun).await;
    assert!(ok, "{told}");
    assert_eq!(turn.received(), before, "{told}");
    assert!(!told.contains("failed"), "{told}");
    assert!(
        told.contains("token unread") && told.contains("nothing leaves"),
        "{told}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_that_scripts_send_count_and_running_them_again_sends_nothing() {
    let mut turn = Turn::new().await;
    let _user = User::agreeing(turn.bench());
    let script = "pm.sendRequest(pm.variables.replaceIn('{{base}}/extra'), (error) => {\n\
                  pm.test('extra is held', () => pm.expect(String(error)).to.include('beyond'));\n\
                  });\n\
                  pm.test('has a method', () => pm.expect(pm.response.json().method).to.eql('GET'));";
    let id = turn.shop.get.clone();
    let mut doc = turn.bench().call("item.read", json!({ "id": id })).await["doc"].clone();
    doc["scripts"] = json!({ "afterResponse": script });
    turn.bench()
        .call("item.save", json!({ "id": id, "doc": doc }))
        .await;
    turn.begins(limits(1, &["send_request"])).await;
    let before = turn.received();

    let (ok, told) = turn.call("send_request", json!({ "id": id })).await;
    assert!(ok, "{told}");
    assert_eq!(turn.received(), before + 1, "{told}");
    assert!(!told.contains("failed"), "{told}");
    assert!(told.contains("extra is held"), "{told}");
    let result: Value = serde_json::from_str(told.lines().next().unwrap()).unwrap();
    assert_eq!(result["visualizer"], "none", "{told}");

    let rerun = json!({ "id": id, "rerun": result["id"] });
    let (ok, told) = turn.call("send_request", rerun).await;
    assert!(ok, "{told}");
    assert!(
        told.contains("has a method") && told.contains("passed"),
        "{told}"
    );
    assert_eq!(turn.received(), before + 1, "{told}");

    let (ok, told) = turn.call("send_request", json!({ "id": id })).await;
    assert!(!ok && told.contains("at most 1 requests"), "{told}");
    assert_eq!(turn.received(), before + 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn running_scripts_again_does_not_sign_in_for_a_request_it_will_not_send() {
    let mut turn = Turn::new().await;
    let _user = User::agreeing(turn.bench());
    let server = &turn.shop.server;
    // Too short a life to be used twice, so each send would fetch its own.
    let token = json!({ "access_token": "t1", "token_type": "Bearer", "expires_in": 1 });
    server.reply("/token", Reply::json(&token));
    let signed = json!({ "kind": "request", "name": "Signed in", "method": "GET",
        "url": "{{base}}/signed", "auth": { "type": "oauth2", "grant_type": "client_credentials",
            "accessTokenUrl": server.url("/token"), "clientId": "app", "clientSecret": "s" } });
    let collection = turn.shop.collection.clone();
    turn.bench().add(Some(&collection), signed).await;
    let id = turn.shop.get.clone();
    let mut doc = turn.bench().call("item.read", json!({ "id": id })).await["doc"].clone();
    let script = "await pm.execution.runRequest('Signed in');";
    doc["scripts"] = json!({ "afterResponse": script });
    turn.bench()
        .call("item.save", json!({ "id": id, "doc": doc }))
        .await;
    user_sends(&turn.shop, &id).await;
    let trail = turn.shop.server.trail();
    assert!(trail.ends_with("/orders /token /signed"), "{trail}");
    turn.begins(limits(1, &["send_request"])).await;
    let (ok, told) = turn.call("send_request", json!({ "id": id })).await;
    assert!(ok, "{told}");
    let result: Value = serde_json::from_str(told.lines().next().unwrap()).unwrap();
    let before = turn.received();

    let rerun = json!({ "id": id, "rerun": result["id"] });
    let (ok, told) = turn.call("send_request", rerun).await;
    assert!(ok, "{told}");
    let trail = turn.shop.server.trail();
    assert_eq!(turn.received(), before, "{trail}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_limit_naming_no_tool_of_the_app_is_refused() {
    let turn = Turn::new().await;
    let params = json!({ "chat": turn.chat, "text": "say x", "limits": limits(1, &["shell"]) });
    let why = turn.bench().fails("chat.send", params).await;
    assert!(
        why.message.contains("no tool named shell"),
        "{}",
        why.message
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_screen_reads_what_an_agent_got_back_even_with_history_off() {
    let turn = Turn::new().await;
    let _user = User::agreeing(turn.bench());
    let mut settings = turn.bench().call("settings.get", json!({})).await;
    settings["history"]["enabled"] = json!(false);
    let params = json!({ "settings": settings });
    turn.bench().call("settings.set", params).await;
    let args = json!({ "item": turn.shop.post });
    assert_eq!(
        turn.bench().call("agent.lastSend", args.clone()).await,
        Value::Null
    );

    let (ok, told) = turn
        .call("send_request", json!({ "id": turn.shop.post }))
        .await;
    assert!(ok, "{told}");
    let report = turn.bench().call("agent.lastSend", args).await;
    assert_eq!(report["history"], Value::Null);
    assert_eq!(report["response"]["status"], 200);
}
