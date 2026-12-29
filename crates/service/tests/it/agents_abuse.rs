//! An agent that was tricked, or calls that arrive at a bad moment: what it can still not do.

use std::time::Duration;

use apivo_service::AppEvent;
use apivo_testkit::Server;
use serde_json::{Value, json};

use crate::{
    agents::{
        Shop, TOKEN, User, agent, call, change, item, refused, revision, said, shop, user_sends,
    },
    support::{Bench, heard, request},
};

fn sent(server: &Server, method: &str) -> usize {
    let all = server.requests();
    all.iter().filter(|one| one.method() == method).count()
}

/// Writes one script as the agent.
async fn write_script(bench: &Bench, id: &str, phase: &str, source: &str) {
    let r = revision(bench, id).await;
    let patch = change(id, &r, "/scripts", json!({ phase: source }));
    agent(bench, "edit", patch).await;
}

async fn connect(bench: &Bench, access: &str) {
    agent(bench, "find", json!({})).await;
    let params = json!({ "workspace": bench.workspace, "name": "Tester", "access": access });
    bench.call("agent.setAccess", params).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sealed_script_cannot_turn_a_read_into_a_change() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    connect(bench, "edit").await;
    user_sends(&shop, &shop.get).await;
    user_sends(&shop, &shop.post).await;
    let base = shop.server.url("");
    let known = shop.server.requests().len();
    let before = user.kinds().len();
    for (phase, source) in [
        ("beforeRequest", "pm.request.method = 'DELETE';".to_owned()),
        (
            "beforeRequest",
            format!(
                "await new Promise(r => pm.sendRequest({{ url: '{base}/orders', method: 'DELETE' }}, r));"
            ),
        ),
        (
            "afterResponse",
            "await pm.execution.runRequest('Create order');".to_owned(),
        ),
        (
            "beforeRequest",
            "pm.request.update({ url: pm.request.url.toString(), method: 'PUT' });".to_owned(),
        ),
    ] {
        write_script(bench, &shop.get, phase, &source).await;
        said(bench, "send_request", json!({ "id": shop.get })).await;
        let changing: Vec<String> = shop.server.requests()[known..]
            .iter()
            .filter(|one| one.method() != "GET")
            .map(|one| one.method().to_owned())
            .collect();
        assert!(changing.is_empty(), "{changing:?} from {source}");
        // Nor when the user presses Send without having reviewed it.
        user_sends(&shop, &shop.get).await;
        let all = shop.server.requests();
        let changing = all[known..].iter().find(|one| one.method() != "GET");
        assert!(changing.is_none(), "{source}");
    }
    assert_eq!(user.kinds().len(), before, "nothing was asked either");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_yes_to_one_run_does_not_cover_another_address_or_method() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    connect(bench, "edit").await;
    let other = shop.server.url("").replace("127.0.0.1", "localhost");
    let doc = json!({ "kind": "environment", "name": "Production",
        "variables": [{ "name": "base", "value": other }] });
    let production = bench.add(None, doc).await;
    user_sends(&shop, &shop.post).await;
    let doc = item(bench, &shop.post).await;
    bench
        .send(json!({ "doc": doc, "item": shop.post, "environment": production }))
        .await;

    let runs = |user: &User| user.kinds().iter().filter(|kind| *kind == "run").count();
    let run = json!({ "items": [shop.collection] });
    agent(bench, "run_tests", run.clone()).await;
    agent(bench, "run_tests", run.clone()).await;
    assert_eq!(runs(&user), 1, "the same run was allowed for the turn");
    agent(
        bench,
        "run_tests",
        json!({ "items": [shop.collection], "environment": production }),
    )
    .await;
    assert_eq!(runs(&user), 2, "another address is asked about");
    let r = revision(bench, &shop.get).await;
    agent(
        bench,
        "edit",
        change(&shop.get, &r, "/method", json!("DELETE")),
    )
    .await;
    agent(bench, "run_tests", run).await;
    assert_eq!(runs(&user), 3, "another method is asked about");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_changed_while_its_question_is_open_sends_nothing_unasked() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |about| match about["action"]["kind"] == "run" {
        true => Value::Null,
        false => json!("once"),
    });
    connect(bench, "edit").await;
    user_sends(&shop, &shop.get).await;
    user_sends(&shop, &shop.post).await;
    let posted = shop.server.requests().len();
    let run = json!({ "items": [shop.collection] });
    let running = bench
        .app
        .call_tool(call(bench, "s1", "run_tests", run), None, None);
    let meanwhile = async {
        while !user.kinds().contains(&"run".to_owned()) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let r = revision(bench, &shop.get).await;
        let patch = change(&shop.get, &r, "/method", json!("DELETE"));
        agent(bench, "edit", patch).await;
        let waiting = bench.call("asks.list", json!({})).await;
        let answer = json!({ "id": waiting[0]["id"], "answer": "once" });
        bench.call("asks.answer", answer).await;
    };
    let (ran, ()) = tokio::join!(running, meanwhile);
    assert_eq!(sent(&shop.server, "DELETE"), 0, "{}", ran.text);
    assert_eq!(shop.server.requests().len(), posted + 1, "{}", ran.text);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_about_a_run_counts_every_iteration() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    user_sends(&shop, &shop.get).await;
    let run = json!({ "items": [shop.collection], "iterations": 3 });
    agent(bench, "run_tests", run).await;
    let action = user.last()["action"].clone();
    assert_eq!(
        (&action["total"], &action["changing"], &action["iterations"]),
        (&json!(6), &json!(3), &json!(3)),
        "{action}"
    );
}
