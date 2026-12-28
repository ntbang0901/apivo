//! The scratch space: try things before having a workspace, then take it all to a real one.

mod mocks;

use std::{fs, path::PathBuf, time::Duration};

use s1post_service::AppEvent;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

/// A workspace open in another window: the scratch space, or the destination.
struct Space {
    id: String,
    path: String,
}

async fn space(bench: &Bench, method: &str, params: Value) -> Space {
    let info = bench.app.call(None, method, params).await;
    let info = info.unwrap_or_else(|error| panic!("{method}: {}", error.message));
    Space {
        id: info["id"].as_str().unwrap().into(),
        path: info["path"].as_str().unwrap().into(),
    }
}

async fn scratch(bench: &Bench) -> Space {
    space(bench, "workspace.scratch", json!({})).await
}

impl Space {
    async fn call(&self, bench: &Bench, method: &str, params: Value) -> Value {
        let result = bench.app.call(Some(&self.id), method, params).await;
        result.unwrap_or_else(|error| panic!("{method}: {}", error.message))
    }

    async fn add(&self, bench: &Bench, parent: Option<&str>, doc: Value) -> String {
        let params = json!({ "doc": doc, "place": { "parent": parent } });
        let created = self.call(bench, "item.create", params).await;
        created["id"].as_str().unwrap().into()
    }

    async fn tree(&self, bench: &Bench) -> Value {
        self.call(bench, "workspace.tree", json!({})).await
    }

    async fn globals(&self, bench: &Bench, variables: Value) {
        let params = json!({ "id": "globals" });
        let mut doc = self.call(bench, "item.read", params).await["doc"].clone();
        doc["variables"] = variables;
        let save = json!({ "id": "globals", "doc": doc });
        self.call(bench, "item.save", save).await;
    }

    async fn preset(&self, bench: &Bench, name: &str, value: &str) {
        let headers = json!([{ "name": "X-Thu", "value": value }]);
        let preset = json!({ "id": "", "name": name, "headers": headers });
        self.call(bench, "presets.save", json!({ "preset": preset }))
            .await;
    }

    async fn presets(&self, bench: &Bench) -> Vec<Value> {
        let list = self.call(bench, "presets.list", json!({})).await;
        let list = list.as_array().unwrap().iter();
        list.map(|one| json!([one["name"], one["headers"][0]["value"]]))
            .collect()
    }

    async fn visible(&self, bench: &Bench, environment: Option<&str>, name: &str) -> Value {
        let params = json!({ "environment": environment });
        let list = self.call(bench, "variables.visible", params).await;
        let found = list.as_array().unwrap().iter();
        let mut found = found.filter(|one| one["name"] == name && one["shadowed"] == false);
        found.next().cloned().unwrap_or(Value::Null)
    }

    async fn history(&self, bench: &Bench) -> usize {
        let list = self.call(bench, "history.list", json!({})).await;
        list.as_array().unwrap().len()
    }

    async fn drafts(&self, bench: &Bench) -> Value {
        self.call(bench, "draft.list", json!({})).await
    }

    async fn cookie_names(&self, bench: &Bench) -> Vec<String> {
        let list = self.call(bench, "cookies.list", json!({})).await;
        let list = list.as_array().unwrap().iter();
        list.map(|one| one["name"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// A scratch space with everything a quick tryout creates.
struct Filled {
    scratch: Space,
    collection: String,
    request: String,
    environment: String,
}

async fn filled(bench: &Bench, server: &Server) -> Filled {
    let scratch = scratch(bench).await;
    let shop = json!({
        "kind": "collection", "name": "Cửa hàng",
        "variables": [{ "name": "duong", "value": "/don" }],
    });
    let collection = scratch.add(bench, None, shop).await;
    let doc = request("Xem đơn", server.url("{{duong}}"));
    let item = scratch.add(bench, Some(&collection), doc.clone()).await;
    let local = json!({
        "kind": "environment", "name": "Máy mình",
        "variables": [{ "name": "khoa", "secret": true }],
    });
    let environment = scratch.add(bench, None, local).await;
    let own = json!({ "scope": environment, "name": "khoa", "value": "rat-kin", "secret": true });
    scratch.call(bench, "variables.set", own).await;
    let own = json!({ "scope": collection, "name": "duong", "value": "/kho", "secret": false });
    scratch.call(bench, "variables.set", own).await;
    let compose = json!({ "doc": doc, "item": item, "environment": environment });
    let params = json!({ "send": "gui", "request": compose });
    scratch.call(bench, "request.send", params).await;
    let unsaved = json!({
        "id": "moi", "saved": null, "parent": collection, "dirty": true,
        "doc": request("Chưa lưu", server.url("/nhap")),
    });
    let params = json!({ "id": "moi", "draft": unsaved });
    scratch.call(bench, "draft.save", params).await;
    Filled {
        scratch,
        collection,
        request: item,
        environment,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_space_is_made_on_first_use_and_stays() {
    let bench = Bench::new().await;
    let contents = bench.call("workspace.scratchContents", json!({})).await;
    assert_eq!(contents["path"], Value::Null);
    assert!(!bench.data_dir().join("scratch").exists());

    let first = scratch(&bench).await;
    assert_eq!(scratch(&bench).await.id, first.id);
    assert!(PathBuf::from(&first.path).starts_with(bench.data_dir().join("scratch")));
    let info = first.call(&bench, "workspace.info", json!({})).await;
    assert_eq!(info["scratch"], true);
    assert_eq!(info["name"], "Scratch space");
    assert_eq!(
        bench.call("workspace.info", json!({})).await["scratch"],
        false
    );
    // Not a workspace the user created, so not in their list.
    let list = bench.call("workspace.list", json!({})).await;
    let ids: Vec<&Value> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["id"])
        .collect();
    assert_eq!(ids, [&json!(bench.workspace)]);

    let bench = bench.restart().await;
    assert_eq!(scratch(&bench).await.id, first.id);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_space_keeps_its_name_and_its_folder() {
    let bench = Bench::new().await;
    let scratch = scratch(&bench).await;
    let elsewhere = bench.dir().join("noi-khac");
    for (method, params) in [
        ("workspace.update", json!({ "name": "Khác" })),
        (
            "workspace.move",
            json!({ "id": scratch.id, "path": elsewhere }),
        ),
        ("workspace.removal", json!({ "id": scratch.id })),
    ] {
        let failed = bench.app.call(Some(&scratch.id), method, params).await;
        let message = failed.expect_err(method).message;
        assert!(message.contains("scratch space"), "{method}: {message}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_would_come_along_is_counted() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let contents = bench.call("workspace.scratchContents", json!({})).await;
    assert_eq!(contents["path"], filled.scratch.path.as_str());
    assert_eq!(
        (
            &contents["collections"],
            &contents["requests"],
            &contents["environments"],
            &contents["sends"],
        ),
        (&json!(1), &json!(2), &json!(1), &json!(1)),
    );
    assert_eq!(
        (&contents["drafts"], &contents["something"]),
        (&json!(1), &json!(true))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_header_preset_alone_is_worth_keeping() {
    let bench = Bench::new().await;
    let scratch = scratch(&bench).await;
    scratch.preset(&bench, "Dò vết", "1").await;
    let contents = bench.call("workspace.scratchContents", json!({})).await;
    assert_eq!(
        (&contents["headerPresets"], &contents["something"]),
        (&json!(1), &json!(true))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn making_a_workspace_takes_the_scratch_space_with_it() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let to = bench.dir().join("du-an");
    let params = json!({ "path": to, "name": "Dự án" });
    let made = space(&bench, "workspace.adopt", params).await;

    assert_eq!(made.id, filled.scratch.id);
    assert_eq!(made.path, to.display().to_string());
    let info = made.call(&bench, "workspace.info", json!({})).await;
    assert_eq!(
        (&info["name"], &info["scratch"]),
        (&json!("Dự án"), &json!(false))
    );
    assert!(to.join("s1post.yaml").is_file() && to.join("collections").is_dir());
    let tree = made.tree(&bench).await;
    assert_eq!(tree["collections"], json!([filled.collection]));
    assert_eq!(tree["environments"], json!([filled.environment]));
    assert_eq!(made.history(&bench).await, 1);
    assert_eq!(
        made.drafts(&bench).await["moi"]["parent"],
        filled.collection.as_str()
    );
    let found = made
        .visible(&bench, Some(&filled.environment), "khoa")
        .await;
    assert_eq!(found["empty"], false);

    let again = scratch(&bench).await;
    assert_ne!(again.id, made.id);
    assert_eq!(again.tree(&bench).await["collections"], json!([]));
    let contents = bench.call("workspace.scratchContents", json!({})).await;
    assert_eq!(contents["something"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_already_has_files_gets_the_scratch_space_inside_it() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let to = bench.dir().join("ma-nguon");
    fs::create_dir(&to).unwrap();
    fs::write(to.join("README.md"), "của repo").unwrap();
    let params = json!({ "path": to, "name": "Dự án" });
    let made = space(&bench, "workspace.adopt", params).await;

    assert_eq!(
        fs::read_to_string(to.join("README.md")).unwrap(),
        "của repo"
    );
    assert_eq!(
        made.tree(&bench).await["collections"],
        json!([filled.collection])
    );
    assert_eq!(made.history(&bench).await, 1);
    assert_eq!(filled.scratch.history(&bench).await, 0);

    let params = json!({ "path": bench.root(), "name": "Đè" });
    let failed = bench.app.call(None, "workspace.adopt", params).await;
    let message = failed.expect_err("already a workspace").message;
    assert!(message.contains("already a workspace"), "{message}");
}

/// The destination has a global of the same name with another value.
async fn receiving(bench: &Bench, filled: &Filled) -> Space {
    let path = bench.dir().join("nhan");
    let params = json!({ "path": path, "name": "Nhận" });
    let target = space(bench, "workspace.create", params).await;
    target
        .globals(bench, json!([{ "name": "chung", "value": "của nơi nhận" }]))
        .await;
    let scratch = &filled.scratch;
    let variables = json!([
        { "name": "chung", "value": "của nháp" },
        { "name": "rieng", "value": "1" },
    ]);
    scratch.globals(bench, variables).await;
    let cookie = json!({
        "name": "phien", "value": "abc", "domain": "example.test", "hostOnly": true,
        "path": "/", "expires": null, "secure": false, "httpOnly": false, "sameSite": null,
    });
    let params = json!({ "cookie": cookie });
    let problem = scratch.call(bench, "cookies.put", params).await;
    assert_eq!(problem, Value::Null);
    target.preset(bench, "Đăng nhập", "của nơi nhận").await;
    scratch.preset(bench, "Đăng nhập", "của nháp").await;
    scratch.preset(bench, "Dò vết", "{{ma}}").await;
    target
}

fn everything(to: &Space) -> Value {
    json!({
        "to": to.path, "collections": true, "environments": true, "datasets": true,
        "history": true, "drafts": true,
    })
}

async fn assert_as_before(bench: &Bench, filled: &Filled, target: &Space) {
    let scratch = &filled.scratch;
    let tree = scratch.tree(bench).await;
    assert_eq!(tree["collections"], json!([filled.collection]));
    assert_eq!(tree["environments"], json!([filled.environment]));
    assert_eq!(
        tree["nodes"][&filled.collection]["children"],
        json!([filled.request])
    );
    assert_eq!(scratch.history(bench).await, 1);
    assert_eq!(
        scratch.drafts(bench).await["moi"]["parent"],
        filled.collection.as_str()
    );
    let found = scratch
        .visible(bench, Some(&filled.environment), "khoa")
        .await;
    assert_eq!(found["empty"], false);
    let tree = target.tree(bench).await;
    assert_eq!(tree["collections"], json!([]));
    assert_eq!(tree["environments"], json!([]));
    assert_eq!(target.history(bench).await, 0);
    assert_eq!(target.drafts(bench).await, json!({}));
    assert_eq!(
        target.visible(bench, None, "chung").await["value"],
        "của nơi nhận"
    );
    assert_eq!(target.visible(bench, None, "rieng").await, Value::Null);
    assert!(target.cookie_names(bench).await.is_empty());
    assert_eq!(
        target.presets(bench).await,
        [json!(["Đăng nhập", "của nơi nhận"])]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_into_a_workspace_takes_everything_and_can_be_undone() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let target = receiving(&bench, &filled).await;
    let moved = bench.call("workspace.absorb", everything(&target)).await;

    assert_eq!(moved["keptGlobals"], json!(["chung"]));
    let tree = target.tree(&bench).await;
    assert_eq!(tree["collections"], json!([filled.collection]));
    assert_eq!(tree["environments"], json!([filled.environment]));
    assert_eq!(target.history(&bench).await, 1);
    assert_eq!(
        target.drafts(&bench).await["moi"]["parent"],
        filled.collection.as_str()
    );
    let found = target
        .visible(&bench, Some(&filled.environment), "khoa")
        .await;
    assert_eq!(found["empty"], false);
    assert_eq!(
        target.visible(&bench, None, "chung").await["value"],
        "của nơi nhận"
    );
    assert_eq!(target.visible(&bench, None, "rieng").await["value"], "1");
    assert_eq!(target.cookie_names(&bench).await, ["phien"]);
    assert_eq!(
        target.presets(&bench).await,
        [
            json!(["Đăng nhập", "của nơi nhận"]),
            json!(["Đăng nhập (2)", "của nháp"]),
            json!(["Dò vết", "{{ma}}"]),
        ]
    );
    assert_eq!(filled.scratch.history(&bench).await, 0);
    assert_eq!(filled.scratch.drafts(&bench).await, json!({}));
    assert_eq!(filled.scratch.tree(&bench).await["collections"], json!([]));

    let params = json!({ "receipt": moved["receipt"] });
    bench.call("workspace.unabsorb", params).await;
    assert_as_before(&bench, &filled, &target).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_what_was_ticked_moves() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let target = receiving(&bench, &filled).await;
    let params = json!({
        "to": target.path, "collections": false, "environments": true, "datasets": false,
        "history": false, "drafts": true,
    });
    bench.call("workspace.absorb", params).await;
    assert_eq!(
        target.tree(&bench).await["environments"],
        json!([filled.environment])
    );
    assert_eq!(target.tree(&bench).await["collections"], json!([]));
    assert_eq!(target.history(&bench).await, 0);
    // The unsaved request moves over, but its intended collection does not.
    assert_eq!(target.drafts(&bench).await["moi"]["parent"], Value::Null);
    assert_eq!(
        filled.scratch.tree(&bench).await["collections"],
        json!([filled.collection])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_failure_while_moving_leaves_both_sides_as_before() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let target = receiving(&bench, &filled).await;
    let db = rusqlite::Connection::open(bench.data_dir().join("s1post.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER hong BEFORE UPDATE OF workspace ON history
         BEGIN SELECT RAISE(ABORT, 'ổ đĩa hỏng'); END",
    )
    .unwrap();
    let failed = bench
        .app
        .call(
            Some(&bench.workspace),
            "workspace.absorb",
            everything(&target),
        )
        .await;
    failed.expect_err("phải báo lỗi");
    assert_as_before(&bench, &filled, &target).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_keeps_its_list_of_environments_when_both_move() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let target = receiving(&bench, &filled).await;
    let chosen = async |space: &Space| {
        let params = json!({ "id": filled.collection });
        let doc = space.call(&bench, "item.read", params).await;
        doc["doc"]["environments"].clone()
    };
    let scratch = &filled.scratch;
    let params = json!({ "id": filled.collection });
    let mut doc = scratch.call(&bench, "item.read", params).await["doc"].clone();
    doc["environments"] = json!([filled.environment]);
    let save = json!({ "id": filled.collection, "doc": doc });
    scratch.call(&bench, "item.save", save).await;

    let moved = bench.call("workspace.absorb", everything(&target)).await;
    assert_eq!(chosen(&target).await, json!([filled.environment]));

    let params = json!({ "receipt": moved["receipt"] });
    bench.call("workspace.unabsorb", params).await;
    assert_eq!(chosen(scratch).await, json!([filled.environment]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_already_fetched_goes_along_and_comes_back() {
    let bench = Bench::new().await;
    let server = Server::start();
    // The receipt carries temporary directory paths with random names. The `~` keeps the check
    // below from matching them by accident.
    let access = "m1~token";
    let token = json!({ "access_token": access, "token_type": "Bearer", "expires_in": 3600 });
    server.reply("/token", Reply::json(&token));
    let filled = filled(&bench, &server).await;
    let target = receiving(&bench, &filled).await;
    let mut doc = request("Đơn", server.url("/don"));
    doc["auth"] = json!({
        "type": "oauth2", "grant_type": "client_credentials",
        "accessTokenUrl": server.url("/token"), "clientId": "ứng dụng", "clientSecret": "b1mat",
    });
    let compose = json!({ "doc": doc });
    let begin = json!({ "login": "l1", "request": compose });
    let login = filled.scratch.call(&bench, "login.begin", begin).await;
    assert_eq!(login["state"], "done");

    let is_signed_in = async |space: &Space| {
        let status = json!({ "request": compose });
        let status = space.call(&bench, "token.status", status).await;
        let Some(token) = status["tokens"].get(0) else {
            return false;
        };
        let shown = space.call(&bench, "token.reveal", json!({ "id": token["id"] }));
        token["active"] == true && shown.await["access"] == access
    };
    assert!(is_signed_in(&filled.scratch).await);
    let moved = bench.call("workspace.absorb", everything(&target)).await;
    assert!(is_signed_in(&target).await);
    assert!(!is_signed_in(&filled.scratch).await);
    assert!(!moved.to_string().contains(access));
    let params = json!({ "receipt": moved["receipt"] });
    bench.call("workspace.unabsorb", params).await;
    assert!(is_signed_in(&filled.scratch).await);
    assert!(!is_signed_in(&target).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_windows_asking_at_once_share_one_scratch_space() {
    let bench = Bench::new().await;
    let asked = (0..8).map(|_| {
        let app = bench.app.clone();
        tokio::spawn(async move { app.call(None, "workspace.scratch", json!({})).await })
    });
    let mut ids = std::collections::BTreeSet::new();
    for one in asked.collect::<Vec<_>>() {
        let info = one
            .await
            .unwrap()
            .unwrap_or_else(|error| panic!("{}", error.message));
        ids.insert(info["id"].as_str().unwrap().to_owned());
    }
    assert_eq!(ids.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_scratch_space_is_reported_instead_of_replaced() {
    let bench = Bench::new().await;
    let first = scratch(&bench).await;
    let bench = bench.restart().await;
    let manifest = PathBuf::from(&first.path).join("s1post.yaml");
    let whole = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, "<<<<<<< hỏng: [").unwrap();
    let failed = bench.app.call(None, "workspace.scratch", json!({})).await;
    let message = failed.expect_err("file hỏng").message;
    assert!(message.contains("s1post.yaml"), "{message}");

    fs::write(&manifest, whole).unwrap();
    assert_eq!(scratch(&bench).await.id, first.id);
}

#[tokio::test(flavor = "multi_thread")]
async fn work_without_an_address_still_counts_as_something() {
    let bench = Bench::new().await;
    let scratch = scratch(&bench).await;
    let something = async || {
        let contents = bench.call("workspace.scratchContents", json!({})).await;
        contents["something"].clone()
    };
    assert_eq!(something().await, false);
    let mut doc = request("Chỉ có body", String::new());
    doc["body"] = json!({ "kind": "json", "text": "{\"ten\": \"Bằng\"}" });
    let draft = json!({ "id": "moi", "saved": null, "parent": null, "dirty": true, "doc": doc });
    scratch
        .call(&bench, "draft.save", json!({ "id": "moi", "draft": draft }))
        .await;
    assert_eq!(something().await, true);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_moves_at_once_do_not_split_the_scratch_space() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let one = receiving(&bench, &filled).await;
    let params = json!({ "path": bench.dir().join("nhan-2"), "name": "Nhận 2" });
    let two = space(&bench, "workspace.create", params).await;
    let (first, second) = tokio::join!(
        bench.app.call(None, "workspace.absorb", everything(&one)),
        bench.app.call(None, "workspace.absorb", everything(&two)),
    );
    let results = [first.is_ok(), second.is_ok()];
    let (mut collections, mut sends) = (vec![], vec![]);
    for target in [&one, &two] {
        let tree = target.tree(&bench).await;
        collections.push(tree["collections"].as_array().unwrap().len());
        sends.push(target.history(&bench).await);
    }
    assert_eq!(
        collections.iter().sum::<usize>(),
        1,
        "{results:?} {collections:?}"
    );
    assert_eq!(collections, sends, "{results:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_still_running_finishes_in_the_new_place() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply(
        "/cham",
        Reply::text("xong").delay(Duration::from_millis(1500)),
    );
    let scratch = scratch(&bench).await;
    let mut events = bench.app.events();
    let params =
        json!({ "send": "gui", "request": { "doc": request("Chậm", server.url("/cham")) } });
    let (app, id) = (bench.app.clone(), scratch.id.clone());
    let sending = tokio::spawn(async move { app.call(Some(&id), "request.send", params).await });
    while server.requests().is_empty() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let params = json!({ "path": bench.dir().join("nhanh"), "name": "Nhanh" });
    let made = space(&bench, "workspace.adopt", params).await;
    let sent = sending.await.unwrap();
    assert!(sent.is_ok(), "{:?}", sent.map_err(|error| error.message));

    // The old directory watcher reports a little late.
    tokio::time::sleep(Duration::from_millis(600)).await;
    while let Ok(Some(envelope)) =
        tokio::time::timeout(Duration::from_millis(50), events.next()).await
    {
        assert!(!matches!(envelope.event, AppEvent::WorkspaceLost));
    }
    assert_eq!(made.history(&bench).await, 1);
    assert!(!PathBuf::from(&scratch.path).exists());
}

/// Relative to the scratch space, up to the temporary directory holding everything of the test.
const OUTSIDE: &str = "../../../ngoài.csv";

/// The scratch datasets: a file in the workspace, an allowed file outside and a lost file.
#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_goes_along_with_what_it_runs_and_comes_back() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let target = receiving(&bench, &filled).await;
    let doc = json!({ "name": "Còn sống", "targets": [filled.collection],
        "schedule": { "cron": "* * * * *", "timezone": "UTC" },
        "run": { "environment": filled.environment } });
    let saved = filled
        .scratch
        .call(&bench, "monitor.save", json!({ "doc": doc }));
    let id = saved.await["id"].clone();
    bench.app.tick(s1post_local::now() + 60_000).await.unwrap();
    let points = json!({ "id": id, "limit": 5 });
    let read = async |space: &Space| {
        let list = space.call(&bench, "monitor.list", json!({})).await;
        let runs = match list[0]["id"].is_string() {
            true => space.call(&bench, "monitor.points", points.clone()).await,
            false => json!([]),
        };
        let on = list[0]["enabled"].clone();
        (list.as_array().unwrap().len(), on, runs)
    };
    let before = read(&filled.scratch).await;
    assert_eq!((before.0, &before.1), (1, &json!(true)), "{before:?}");
    assert_eq!(before.2.as_array().unwrap().len(), 1);

    let moved = bench.call("workspace.absorb", everything(&target)).await;
    assert_eq!(read(&target).await, before);
    assert_eq!(read(&filled.scratch).await.0, 0);
    let run = json!({ "run": before.2[0]["run"] });
    target.call(&bench, "run.open", run.clone()).await;
    assert!(
        PathBuf::from(&target.path)
            .join("monitors/con-song.yaml")
            .exists()
    );

    let params = json!({ "receipt": moved["receipt"] });
    bench.call("workspace.unabsorb", params).await;
    assert_eq!(read(&filled.scratch).await, before);
    assert_eq!(read(&target).await.0, 0);
    filled.scratch.call(&bench, "run.open", run).await;
    assert_as_before(&bench, &filled, &target).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_stays_when_its_collection_stays() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let target = receiving(&bench, &filled).await;
    let doc = json!({ "name": "Còn sống", "targets": [filled.collection],
        "schedule": { "cron": "* * * * *", "timezone": "UTC" } });
    let saved = filled
        .scratch
        .call(&bench, "monitor.save", json!({ "doc": doc }));
    let id = saved.await["id"].clone();
    bench.app.tick(s1post_local::now() + 60_000).await.unwrap();
    let mut params = everything(&target);
    params["collections"] = json!(false);
    bench.call("workspace.absorb", params).await;
    let points = filled
        .scratch
        .call(&bench, "monitor.points", json!({ "id": id, "limit": 1 }));
    let run = json!({ "run": points.await[0]["run"] });
    filled.scratch.call(&bench, "run.open", run).await;
    let there = target.call(&bench, "monitor.list", json!({})).await;
    assert_eq!(there, json!([]));
}

async fn dataset(bench: &Bench, scratch: &Space, outside: &str) -> String {
    let files = PathBuf::from(&scratch.path).join("datasets/files");
    fs::create_dir_all(&files).unwrap();
    fs::write(files.join("khách.csv"), "ma,ten\n1,An\n2,Bình\n").unwrap();
    fs::write(bench.dir().join("ngoài.csv"), "ma\n9\n").unwrap();
    let trust = json!({ "path": outside });
    scratch.call(bench, "dataset.trust", trust).await;
    let doc = json!({
        "kind": "dataset", "name": "Khách",
        "sources": [
            { "id": "s1", "name": "khach", "kind": "file", "path": "datasets/files/khách.csv" },
            { "id": "s2", "name": "ngoai", "kind": "file", "path": outside },
            { "id": "s3", "name": "mat", "kind": "file", "path": "datasets/files/mất.csv" },
        ],
        "views": [{ "id": "v1", "name": "tất cả", "query": "SELECT ten FROM khach" }],
    });
    scratch.add(bench, None, doc).await
}

async fn sources(bench: &Bench, space: &Space, id: &str) -> Vec<(String, Value)> {
    let shape = space
        .call(bench, "dataset.shape", json!({ "id": id }))
        .await;
    let sources = shape["sources"].as_array().unwrap().iter();
    sources
        .map(|one| (one["status"].as_str().unwrap().into(), one["rows"].clone()))
        .collect()
}

async fn names(bench: &Bench, space: &Space, id: &str) -> Value {
    let ask = json!({ "id": id, "what": { "view": "v1" }, "params": [], "job": space.id });
    let answer = space.call(bench, "dataset.query", ask).await;
    let rows = answer["page"].as_array().unwrap().iter();
    rows.map(|row| row["cells"][0]["text"].clone()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dataset_moves_with_its_data_and_comes_back() {
    let bench = Bench::new().await;
    let scratch = scratch(&bench).await;
    let id = dataset(&bench, &scratch, OUTSIDE).await;
    let found = [
        ("ready".to_owned(), json!(2)),
        ("ready".to_owned(), json!(1)),
        ("missing".to_owned(), Value::Null),
    ];
    assert_eq!(sources(&bench, &scratch, &id).await, found);
    let contents = bench.call("workspace.scratchContents", json!({})).await;
    assert_eq!(
        (&contents["datasets"], &contents["something"]),
        (&json!(1), &json!(true))
    );

    // The destination already has files with the data file's and the lost file's names, with other
    // content.
    let path = bench.dir().join("nhan");
    let params = json!({ "path": path, "name": "Nhận" });
    let target = space(&bench, "workspace.create", params).await;
    let theirs = path.join("datasets/files");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("khách.csv"), "ten\ncủa nơi nhận\n").unwrap();
    fs::write(theirs.join("mất.csv"), "ten\ncủa nơi nhận\n").unwrap();

    let moved = bench.call("workspace.absorb", everything(&target)).await;
    assert_eq!(target.tree(&bench).await["datasets"], json!([id]));
    assert_eq!(scratch.tree(&bench).await["datasets"], Value::Null);
    assert_eq!(sources(&bench, &target, &id).await, found);
    assert_eq!(names(&bench, &target, &id).await, json!(["An", "Bình"]));
    let doc = target.call(&bench, "item.read", json!({ "id": id })).await;
    assert_eq!(
        doc["doc"]["sources"][0]["path"],
        "datasets/files/khách-2.csv"
    );

    let params = json!({ "receipt": moved["receipt"] });
    bench.call("workspace.unabsorb", params).await;
    assert_eq!(target.tree(&bench).await["datasets"], Value::Null);
    assert_eq!(sources(&bench, &scratch, &id).await, found);
    assert_eq!(names(&bench, &scratch, &id).await, json!(["An", "Bình"]));
    let mut left: Vec<String> = fs::read_dir(&theirs)
        .unwrap()
        .map(|one| one.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["khách.csv", "mất.csv"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn making_a_workspace_takes_datasets_along_whatever_the_folder_holds() {
    for has_files in [false, true] {
        let bench = Bench::new().await;
        let scratch = scratch(&bench).await;
        let outside = bench.dir().join("ngoài.csv");
        let id = dataset(&bench, &scratch, outside.to_str().unwrap()).await;
        let to = bench.dir().join("du-an");
        if has_files {
            fs::create_dir(&to).unwrap();
            fs::write(to.join("README.md"), "của repo").unwrap();
        }
        let params = json!({ "path": to, "name": "Dự án" });
        let made = space(&bench, "workspace.adopt", params).await;
        assert_eq!(names(&bench, &made, &id).await, json!(["An", "Bình"]));
        assert!(to.join("datasets/files/khách.csv").is_file());
        let status = sources(&bench, &made, &id).await;
        assert_eq!(status[1].0, "ready", "the file exists: {has_files}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failure_while_moving_a_dataset_leaves_no_data_behind() {
    let bench = Bench::new().await;
    let server = Server::start();
    let filled = filled(&bench, &server).await;
    let id = dataset(&bench, &filled.scratch, OUTSIDE).await;
    let target = receiving(&bench, &filled).await;
    let db = rusqlite::Connection::open(bench.data_dir().join("s1post.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER hong BEFORE UPDATE OF workspace ON history
         BEGIN SELECT RAISE(ABORT, 'ổ đĩa hỏng'); END",
    )
    .unwrap();
    let moving = bench
        .app
        .call(None, "workspace.absorb", everything(&target));
    moving.await.expect_err("phải báo lỗi");
    assert_as_before(&bench, &filled, &target).await;
    assert_eq!(
        names(&bench, &filled.scratch, &id).await,
        json!(["An", "Bình"])
    );
    assert!(
        !PathBuf::from(&target.path)
            .join("datasets/files/khách.csv")
            .exists()
    );
}

/// The scratch space has a collection using `proto/shop.proto` and an unsaved item using another
/// file.
async fn with_protos(bench: &Bench) -> (Space, PathBuf) {
    let scratch = scratch(bench).await;
    let folder = PathBuf::from(&scratch.path).join("proto");
    fs::create_dir_all(&folder).unwrap();
    for name in ["shop", "chung", "nhap"] {
        fs::write(folder.join(format!("{name}.proto")), proto("nhap")).unwrap();
    }
    let definition = json!({ "files": ["proto/shop.proto", "proto/chung.proto"] });
    let shop = json!({ "kind": "collection", "name": "Kho", "grpc": { "definition": definition } });
    scratch.add(bench, None, shop).await;
    let unsaved = json!({
        "id": "moi", "saved": null, "parent": null, "dirty": true,
        "doc": {
            "kind": "grpc", "name": "Đơn", "url": "localhost:1",
            "definition": { "files": ["proto/nhap.proto"] },
        },
    });
    let params = json!({ "id": "moi", "draft": unsaved });
    scratch.call(bench, "draft.save", params).await;
    (scratch, folder)
}

fn proto(package: &str) -> String {
    format!("syntax = \"proto3\";\npackage {package};\n")
}

#[tokio::test(flavor = "multi_thread")]
async fn proto_files_go_with_the_scratch_space_and_come_back() {
    let bench = Bench::new().await;
    let (_, folder) = with_protos(&bench).await;
    let path = bench.dir().join("nhan");
    let params = json!({ "path": path, "name": "Nhận" });
    let target = space(&bench, "workspace.create", params).await;
    let theirs = path.join("proto");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("chung.proto"), proto("ho")).unwrap();

    let moved = bench.call("workspace.absorb", everything(&target)).await;
    assert_eq!(moved["keptFiles"], json!(["proto/chung.proto"]), "{moved}");
    for name in ["shop.proto", "nhap.proto"] {
        let text = fs::read_to_string(theirs.join(name)).unwrap();
        assert_eq!(text, proto("nhap"), "{name}");
    }

    let params = json!({ "receipt": moved["receipt"] });
    bench.call("workspace.unabsorb", params).await;
    let left: Vec<String> = fs::read_dir(&theirs)
        .unwrap()
        .map(|one| one.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(left, ["chung.proto"]);
    assert_eq!(
        fs::read_to_string(theirs.join("chung.proto")).unwrap(),
        proto("ho")
    );
    assert!(folder.join("shop.proto").is_file());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failure_while_moving_leaves_no_proto_file_behind() {
    let bench = Bench::new().await;
    with_protos(&bench).await;
    let path = bench.dir().join("nhan");
    let params = json!({ "path": path, "name": "Nhận" });
    let target = space(&bench, "workspace.create", params).await;
    let db = rusqlite::Connection::open(bench.data_dir().join("s1post.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER hong BEFORE UPDATE OF workspace ON draft
         BEGIN SELECT RAISE(ABORT, 'ổ đĩa hỏng'); END",
    )
    .unwrap();
    let moving = bench
        .app
        .call(None, "workspace.absorb", everything(&target));
    moving.await.expect_err("phải báo lỗi");
    assert!(!path.join("proto").exists());
}
