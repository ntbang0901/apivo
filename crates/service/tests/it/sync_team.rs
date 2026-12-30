//! A team of three on one server: joining with a one-time code, who can open what, and someone
//! being turned off while the others carry on.

use apivo_server::{account::member, testing::TestServer};
use serde_json::{Value, json};

use crate::{
    agents::{User, agent, change, revision},
    support::Bench,
    sync::{by_hand, find, item, link, set, shop, sign_in, sync},
};

const CHOSEN: &str = "a password of their own, long";

/// What `apivo-server member add` does. Returns the one-time code.
async fn add_member(server: &TestServer, login: &'static str, name: &'static str) -> String {
    server
        .write(move |tx| {
            let by = member::By::default();
            member::add(
                tx.db,
                tx.now,
                by,
                login,
                Some(name),
                member::Role::Developer,
            )?;
            let found = member::find(tx.db, login)?;
            Ok(member::code(tx.db, tx.now, &found)?.0)
        })
        .await
}

async fn peek(bench: &Bench, server: &TestServer) -> Value {
    bench
        .call("remote.peek", json!({ "text": link(server) }))
        .await
}

fn choose(peeked: &Value, login: &str, code: &str, password: &str) -> Value {
    json!({ "server": peeked["server"], "address": peeked["address"], "pin": peeked["pin"],
            "login": login, "code": code, "password": password })
}

fn credentials(peeked: &Value, login: &str, password: &str) -> Value {
    json!({ "server": peeked["server"], "address": peeked["address"], "pin": peeked["pin"],
            "login": login, "password": password, "stay": true })
}

/// Joins with the code and returns the server ID.
async fn join(bench: &Bench, server: &TestServer, login: &'static str) -> String {
    let code = add_member(server, login, login).await;
    let peeked = peek(bench, server).await;
    bench
        .call(
            "remote.choosePassword",
            choose(&peeked, login, &code, CHOSEN),
        )
        .await;
    let signed = bench
        .call("remote.signIn", credentials(&peeked, login, CHOSEN))
        .await;
    signed["id"].as_str().unwrap().into()
}

async fn spaces(bench: &Bench, server: &str) -> Vec<Value> {
    let found = bench
        .call("remote.workspaces", json!({ "server": server }))
        .await;
    found.as_array().unwrap().clone()
}

/// Downloads the workspace into a new folder and makes it the open one.
async fn download(bench: &mut Bench, server: &str, workspace: &Value) {
    let path = bench.dir().join("team");
    let params = json!({ "server": server, "workspace": workspace, "path": path });
    bench.call("sync.checkout", params).await;
    let opened = bench
        .app
        .call(None, "workspace.open", json!({ "path": path }))
        .await
        .unwrap();
    bench.workspace = opened["id"].as_str().unwrap().into();
    by_hand(bench).await;
}

/// The owner uploads "Kho" for the whole team.
async fn shared(server: &TestServer, access: &str) -> (Bench, String) {
    let owner = Bench::new().await;
    let id = sign_in(&owner, server, &server.owner).await;
    shop(&owner).await;
    let params = json!({ "server": id, "access": access });
    owner.call("sync.connect", params).await;
    by_hand(&owner).await;
    (owner, id)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newcomer_uses_the_code_once_and_edits_what_the_team_shares() {
    let server = TestServer::start().await;
    let (owner, _) = shared(&server, "teamEdit").await;
    let mut linh = Bench::new().await;
    let code = add_member(&server, "linh", "Trần Linh").await;
    let peeked = peek(&linh, &server).await;

    let short = choose(&peeked, "linh", &code, "short");
    let error = linh.fails("remote.choosePassword", short).await;
    assert!(error.message.contains("12"), "{}", error.message);
    let other = choose(&peeked, "an", &code, CHOSEN);
    let error = linh.fails("remote.choosePassword", other).await;
    assert!(error.message.contains("username"), "{}", error.message);
    let params = choose(&peeked, " Linh ", &code, CHOSEN);
    linh.call("remote.choosePassword", params.clone()).await;
    let error = linh.fails("remote.choosePassword", params).await;
    assert!(error.message.contains("one-time code"), "{}", error.message);

    let signed = linh
        .call("remote.signIn", credentials(&peeked, "linh", CHOSEN))
        .await;
    let id = signed["id"].as_str().unwrap().to_owned();
    let found = spaces(&linh, &id).await;
    let kho = found.iter().find(|one| one["name"] == "Kho").unwrap();
    assert_eq!(kho["canEdit"], true, "{kho}");
    download(&mut linh, &id, &kho["id"]).await;
    assert_eq!(
        linh.call("sync.access", json!({})).await,
        json!({ "access": "teamEdit", "canChange": false })
    );

    let one = find(&linh, "Một").await;
    set(&linh, &one, json!({ "url": "https://linh.test/moi" })).await;
    sync(&linh).await;
    sync(&owner).await;
    assert_eq!(
        item(&owner, &one).await["doc"]["url"],
        "https://linh.test/moi"
    );
    let log = owner.call("sync.log", json!({})).await;
    assert!(log.to_string().contains("Trần Linh"), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn who_can_open_a_workspace_is_chosen_and_can_be_changed() {
    let server = TestServer::start().await;
    let (owner, _) = shared(&server, "private").await;
    let linh = Bench::new().await;
    let id = join(&linh, &server, "linh").await;
    let names =
        |found: Vec<Value>| -> Vec<Value> { found.iter().map(|one| one["name"].clone()).collect() };
    assert!(!names(spaces(&linh, &id).await).contains(&json!("Kho")));
    assert_eq!(
        owner.call("sync.access", json!({})).await,
        json!({ "access": "private", "canChange": true })
    );

    let changed = owner
        .call("sync.setAccess", json!({ "access": "teamView" }))
        .await;
    assert_eq!(changed["access"], "teamView");
    let found = spaces(&linh, &id).await;
    let kho = found.iter().find(|one| one["name"] == "Kho").unwrap();
    assert_eq!(kho["canEdit"], false, "{kho}");

    owner
        .call("sync.setAccess", json!({ "access": "private" }))
        .await;
    assert!(!names(spaces(&linh, &id).await).contains(&json!("Kho")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_is_changed_from_the_app_and_the_other_machine_is_signed_out() {
    let server = TestServer::start().await;
    let laptop = Bench::new().await;
    let id = join(&laptop, &server, "linh").await;
    let desktop = Bench::new().await;
    let peeked = peek(&desktop, &server).await;
    desktop
        .call("remote.signIn", credentials(&peeked, "linh", CHOSEN))
        .await;

    let wrong =
        json!({ "server": id, "old": "not the password at all", "new": "the next password" });
    let error = laptop.fails("remote.changePassword", wrong).await;
    assert!(
        error.message.contains("wrong password"),
        "{}",
        error.message
    );
    let change = json!({ "server": id, "old": CHOSEN, "new": "the next password" });
    laptop.call("remote.changePassword", change).await;
    // This machine stays signed in, the other one does not.
    spaces(&laptop, &id).await;
    let error = desktop
        .fails("remote.workspaces", json!({ "server": id }))
        .await;
    assert_eq!(error.detail.unwrap()["remote"], "noKey");
    let old = credentials(&peeked, "linh", CHOSEN);
    desktop.fails("remote.signIn", old).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_one_of_three_off_stops_only_them() {
    let server = TestServer::start().await;
    let (owner, _) = shared(&server, "teamEdit").await;
    let (mut linh, mut minh) = (Bench::new().await, Bench::new().await);
    let linh_server = join(&linh, &server, "linh").await;
    let kho = spaces(&linh, &linh_server)
        .await
        .into_iter()
        .find(|one| one["name"] == "Kho")
        .unwrap()["id"]
        .clone();
    download(&mut linh, &linh_server, &kho).await;
    let minh_server = join(&minh, &server, "minh").await;
    download(&mut minh, &minh_server, &kho).await;

    let one = find(&owner, "Một").await;
    let two = find(&owner, "Hai").await;
    set(&linh, &one, json!({ "description": "from linh" })).await;
    sync(&linh).await;
    sync(&minh).await;
    assert_eq!(item(&minh, &one).await["doc"]["description"], "from linh");

    server
        .write(|tx| {
            let (_, revoked) = member::turn_off(tx.db, tx.now, member::By::default(), "linh")?;
            tx.changed(|changes| changes.credentials.extend(revoked));
            Ok(())
        })
        .await;
    set(
        &linh,
        &one,
        json!({ "description": "after being turned off" }),
    )
    .await;
    set(&minh, &two, json!({ "description": "from minh" })).await;
    sync(&minh).await;
    let state = sync(&linh).await;
    assert_eq!(state["phase"], "signedOut", "{state}");
    sync(&owner).await;
    assert_eq!(item(&owner, &one).await["doc"]["description"], "from linh");
    assert_eq!(item(&owner, &two).await["doc"]["description"], "from minh");
    // What they typed stays on their machine, and nothing new reaches it.
    assert_eq!(
        item(&linh, &one).await["doc"]["description"],
        "after being turned off"
    );
    assert_ne!(item(&linh, &two).await["doc"]["description"], "from minh");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_agent_changed_is_shared_and_undone_around_the_work_of_the_others() {
    let server = TestServer::start().await;
    let (owner, _) = shared(&server, "teamEdit").await;
    let mut linh = Bench::new().await;
    let id = join(&linh, &server, "linh").await;
    let found = spaces(&linh, &id).await;
    let kho = found.iter().find(|one| one["name"] == "Kho").unwrap();
    download(&mut linh, &id, &kho["id"]).await;
    let one = find(&owner, "Một").await;
    let waiting = async || owner.call("agent.scripts", json!({})).await;

    let _user = User::agreeing(&owner);
    let r = revision(&owner, &one).await;
    agent(&owner, "edit", change(&one, &r, "/name", json!("Agent"))).await;
    let r = revision(&owner, &one).await;
    let script = json!({ "afterResponse": "pm.test('agent', () => {});" });
    agent(&owner, "edit", change(&one, &r, "/scripts", script)).await;
    let scripts = waiting().await;
    assert_eq!(scripts.as_array().unwrap().len(), 1);
    let review = async |approved: bool| {
        let params = json!({ "hash": scripts[0]["hash"], "approved": approved });
        owner.call("agent.review", params).await
    };
    review(true).await;
    sync(&owner).await;
    sync(&linh).await;
    assert_eq!(item(&linh, &one).await["doc"]["name"], "Agent");
    review(false).await;

    set(&linh, &one, json!({ "description": "from linh" })).await;
    let script = json!({ "afterResponse": "pm.test('agent and linh', () => {});" });
    set(&linh, &one, json!({ "scripts": script })).await;
    sync(&linh).await;
    sync(&owner).await;
    // Someone else editing the script is not the user reviewing it.
    let scripts = waiting().await;
    assert!(
        scripts.as_array().unwrap().iter().any(|script| {
            script["approved"] == false && script.to_string().contains("agent and linh")
        }),
        "{scripts}"
    );

    let activity = owner.call("agent.activity", json!({})).await;
    let turn = activity["turns"][0]["id"].clone();
    let report = owner.call("agent.undo", json!({ "turn": turn })).await;
    assert_eq!(
        report["needsChoice"][0]["parts"],
        json!(["scripts"]),
        "{report}"
    );
    sync(&owner).await;
    sync(&linh).await;
    for bench in [&owner, &linh] {
        let doc = item(bench, &one).await["doc"].clone();
        assert_eq!(doc["name"], "Một");
        assert_eq!(doc["description"], "from linh");
        assert_eq!(
            doc["scripts"]["afterResponse"],
            "pm.test('agent and linh', () => {});"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_an_agent_wrote_reaches_the_team_only_after_review() {
    let server = TestServer::start().await;
    let (owner, _) = shared(&server, "teamEdit").await;
    let mut linh = Bench::new().await;
    let id = join(&linh, &server, "linh").await;
    let found = spaces(&linh, &id).await;
    let kho = found.iter().find(|one| one["name"] == "Kho").unwrap();
    download(&mut linh, &id, &kho["id"]).await;
    let one = find(&owner, "Một").await;
    let two = find(&owner, "Hai").await;

    let _user = User::agreeing(&owner);
    let r = revision(&owner, &one).await;
    let script = json!({ "afterResponse": "console.log('from the agent');" });
    agent(&owner, "edit", change(&one, &r, "/scripts", script)).await;
    let new = json!({ "inside": find(&owner, "Cửa hàng 📚").await, "items": [
        { "kind": "folder", "name": "New", "scripts": { "beforeRequest": "console.log('new');" },
          "children": [{ "name": "Child", "url": "https://a.test/child" }] }
    ] });
    agent(&owner, "create", new).await;
    set(&owner, &two, json!({ "description": "by hand" })).await;
    let state = sync(&owner).await;
    assert_eq!(state["held"], 2, "{state}");
    let held = owner.call("sync.held", json!({})).await;
    let request = json!({ "id": one, "name": "Một", "reason": "unreviewed" });
    assert!(held.as_array().unwrap().contains(&request), "{held}");
    // On another machine the script would run with that person's secrets, and nothing there says
    // that an agent wrote it.
    sync(&linh).await;
    let got = item(&linh, &one).await["doc"].clone();
    assert!(!got.to_string().contains("from the agent"), "{got}");
    let tree = linh.call("workspace.tree", json!({})).await.to_string();
    assert!(!tree.contains("New") && !tree.contains("Child"), "{tree}");
    assert_eq!(item(&linh, &two).await["doc"]["description"], "by hand");

    // What the others change still comes in meanwhile.
    set(&linh, &one, json!({ "description": "from linh" })).await;
    sync(&linh).await;
    sync(&owner).await;
    let mine = item(&owner, &one).await["doc"].clone();
    assert_eq!(mine["description"], "from linh");
    assert!(mine.to_string().contains("from the agent"), "{mine}");

    let waiting = owner.call("agent.scripts", json!({})).await;
    for script in waiting.as_array().unwrap() {
        let approve = json!({ "hash": script["hash"], "approved": true });
        owner.call("agent.review", approve).await;
    }
    let state = sync(&owner).await;
    assert_eq!(state["held"], 0, "{state}");
    sync(&linh).await;
    let got = item(&linh, &one).await["doc"].clone();
    assert!(got.to_string().contains("from the agent"), "{got}");
    find(&linh, "Child").await;
}
