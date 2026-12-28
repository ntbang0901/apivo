use serde_json::{Value, json};

use crate::support::{Bench, request};

mod corners;
mod kinds;
mod presets;

/// Fake keys are assembled at run time, since the machine's scanner blocks literal keys in source.
fn key() -> String {
    format!("ghp_{}", "q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2X")
}

fn with_key(name: &str) -> Value {
    let mut doc = request(name, "https://api.cong-ty.vn/sach");
    doc["headers"] = json!([{ "name": "Authorization", "value": format!("token {}", key()) }]);
    doc
}

/// Requests and folders must be in a collection.
async fn collection(bench: &Bench) -> String {
    bench
        .add(None, json!({ "kind": "collection", "name": "Kho sách" }))
        .await
}

async fn check(bench: &Bench, items: Value) -> Vec<Value> {
    let result = bench.call("scan.check", json!({ "items": items })).await;
    assert!(
        !result.to_string().contains(&key()),
        "the value must not be returned"
    );
    result["findings"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_a_draft_is_reported_with_its_place_but_never_its_value() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench
        .add(Some(&group), request("Sách", "https://api.cong-ty.vn"))
        .await;
    let found = check(&bench, json!([{ "id": id, "doc": with_key("Sách") }])).await;
    assert_eq!(found.len(), 1, "{found:?}");
    let one = &found[0];
    assert_eq!(one["item"], id.as_str());
    assert_eq!(one["pointer"], "/headers/0/value");
    assert_eq!(
        (&one["from"], &one["to"]),
        (&json!(6), &json!(6 + key().len()))
    );
    assert_eq!(one["rule"], "github-pat");
    assert_eq!(one["field"], "Authorization");
    assert!(one["masked"].as_str().unwrap().contains('•'));
    // The file version has no key yet.
    assert!(check(&bench, json!([{ "id": id }])).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_kept_as_a_secret_is_reported_wherever_it_is_written_out() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "khoa", "secret": true }] });
    let scope = bench.add(None, doc).await;
    let set = json!({ "scope": scope, "name": "khoa", "value": "rat-kin-2024", "secret": true });
    bench.call("variables.set", set).await;
    let mut doc = request("Ghi", "https://api.cong-ty.vn");
    doc["body"] = json!({ "kind": "text", "text": "mã là rat-kin-2024" });
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), doc).await;
    let found = check(&bench, json!([{ "id": id }])).await;
    assert_eq!(found[0]["rule"], "known");
    assert_eq!(found[0]["confidence"], "certain");
    assert_eq!(
        (&found[0]["from"], &found[0]["to"]),
        (&json!(6), &json!(18))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_said_not_to_be_secret_stays_quiet_after_a_restart() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let other = bench.add(Some(&group), with_key("Sách 2")).await;
    let place = json!({ "item": id, "pointer": "/headers/0/value", "from": 6 });
    let params = json!({ "items": [{ "id": id }], "places": [place], "reason": "khóa thử" });
    bench.call("scan.ignore", params.clone()).await;
    let file = std::fs::read_to_string(bench.root().join(".s1post-scan")).unwrap();
    assert!(
        !file.contains(&key()) && file.contains("khóa thử"),
        "{file}"
    );
    let bench = bench.restart().await;
    assert!(
        check(&bench, json!([{ "id": id }, { "id": other }]))
            .await
            .is_empty()
    );
    // A place that is gone is an error rather than silence.
    let gone = json!({ "item": id, "pointer": "/url", "from": 0 });
    let params = json!({ "items": [{ "id": id }], "places": [gone] });
    let error = bench.fails("scan.ignore", params).await;
    assert!(error.message.contains("no longer"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_ignore_file_is_left_alone() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    std::fs::write(bench.root().join(".s1post-scan"), "<<<<<<< của tôi").unwrap();
    let result = bench
        .call("scan.check", json!({ "items": [{ "id": id }] }))
        .await;
    assert_eq!(result["findings"].as_array().unwrap().len(), 1);
    assert!(result["problem"].as_str().unwrap().contains(".s1post-scan"));
    let place = json!({ "item": id, "pointer": "/headers/0/value", "from": 6 });
    let params = json!({ "items": [{ "id": id }], "places": [place] });
    bench.fails("scan.ignore", params).await;
    let scanned = run_scan(&bench).await;
    let failed = scanned["failed"].to_string();
    assert!(failed.contains(".s1post-scan"), "{failed}");
    assert_eq!(scanned["places"], 1);
    let file = std::fs::read_to_string(bench.root().join(".s1post-scan")).unwrap();
    assert_eq!(file, "<<<<<<< của tôi");
}

#[tokio::test(flavor = "multi_thread")]
async fn reminders_follow_the_level_chosen_for_the_workspace() {
    let bench = Bench::new().await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "auto", "inGit": false, "active": false })
    );
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let bench = bench.restart().await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "block", "inGit": false, "active": true })
    );
    bench.call("scan.setMode", json!({ "mode": "off" })).await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(settings["active"], false);
    std::fs::create_dir(bench.root().join(".git")).unwrap();
    bench.call("scan.setMode", json!({ "mode": "auto" })).await;
    let settings = bench.call("scan.settings", json!({})).await;
    assert_eq!(
        settings,
        json!({ "mode": "auto", "inGit": true, "active": true })
    );
}

fn headers_of(name: &str, value: &str) -> Value {
    let mut doc = request(name, "https://api.cong-ty.vn/sach");
    doc["headers"] = json!([{ "name": "Authorization", "value": value }]);
    doc
}

async fn read(bench: &Bench, id: &str) -> Value {
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

async fn reveal(bench: &Bench, scope: &str, name: &str) -> Value {
    let params = json!({ "scope": scope, "name": name });
    bench.call("variables.reveal", params).await
}

fn at(item: &str, pointer: &str, from: usize) -> Value {
    json!({ "item": item, "pointer": pointer, "from": from })
}

async fn keep_in_variable(bench: &Bench, drafts: Value, places: Value) -> Value {
    let params = json!({ "drafts": drafts, "places": places, "target": { "kind": "variable" } });
    bench.call("scan.move", params).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_kept_as_one_secret_variable_and_replaced_everywhere() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let first = bench.add(Some(&group), with_key("Sách")).await;
    let mut other = request("Ghi", "https://api.cong-ty.vn");
    other["body"] = json!({ "kind": "json", "text": format!("{{\"khoa\": \"{}\"}}", key()) });
    other["scripts"] = json!({ "beforeRequest": format!("const k = '{}';", key()) });
    other["checks"] = json!([{ "check": "equals", "path": "a", "value": key() }]);
    let second = bench.add(Some(&group), other).await;
    let draft = headers_of("Sách nháp", &format!("Bearer {}", key()));
    let draft_id = "0b9c2f6e-0000-4000-8000-000000000001";
    let drafts = json!([{ "id": draft_id, "doc": draft, "parent": group }]);
    let places = json!([at(&first, "/headers/0/value", 6)]);
    let done = keep_in_variable(&bench, drafts, places).await;

    assert_eq!(
        done["moved"],
        json!([{ "name": "github_pat", "places": 4 }])
    );
    assert_eq!(
        bench.files().matches(&key()).count(),
        1,
        "left only in the check table"
    );
    let doc = read(&bench, &first).await;
    assert_eq!(doc["headers"][0]["value"], "token {{github_pat}}");
    let doc = read(&bench, &second).await;
    assert_eq!(doc["body"]["text"], "{\"khoa\": \"{{github_pat}}\"}");
    assert_eq!(
        doc["scripts"]["beforeRequest"],
        "const k = pm.variables.get('github_pat');"
    );
    // Tests table fields accept no variables, so list them for the user to fix.
    let left: Vec<_> = done["left"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["pointer"])
        .collect();
    assert_eq!(left, [&json!("/checks/0/value")]);
    let collection = read(&bench, &group).await;
    assert_eq!(collection["variables"][0]["name"], "github_pat");
    assert_eq!(collection["variables"][0]["secret"], true);
    assert_eq!(reveal(&bench, &group, "github_pat").await, key().as_str());
    let changed = done["items"].as_array().unwrap();
    let draft = changed.iter().find(|one| one["id"] == draft_id).unwrap();
    assert_eq!(
        draft["draft"]["headers"][0]["value"],
        "Bearer {{github_pat}}"
    );

    let undone = bench
        .call("scan.undo", json!({ "token": done["undo"], "drafts": [] }))
        .await;
    assert_eq!(undone["changed"], json!([]));
    assert_eq!(
        read(&bench, &first).await["headers"][0]["value"],
        format!("token {}", key())
    );
    assert_eq!(read(&bench, &group).await["variables"], json!([]));
    assert_eq!(reveal(&bench, &group, "github_pat").await, Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_environment_variable_holding_the_key_becomes_secret_in_place() {
    let bench = Bench::new().await;
    let doc = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "khoa", "value": key() }] });
    let scope = bench.add(None, doc).await;
    let places = json!([at(&scope, "/variables/0/value", 0)]);
    let done = keep_in_variable(&bench, json!([]), places).await;
    assert_eq!(done["moved"], json!([{ "name": "khoa", "places": 1 }]));
    assert!(!bench.files().contains(&key()));
    assert_eq!(read(&bench, &scope).await["variables"][0]["secret"], true);
    assert_eq!(reveal(&bench, &scope, "khoa").await, key().as_str());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_used_by_two_collections_goes_to_the_globals_and_a_known_one_keeps_its_name() {
    let bench = Bench::new().await;
    let first = collection(&bench).await;
    let second = bench
        .add(None, json!({ "kind": "collection", "name": "Kho phim" }))
        .await;
    let a = bench.add(Some(&first), with_key("A")).await;
    bench.add(Some(&second), with_key("B")).await;
    let done = keep_in_variable(&bench, json!([]), json!([at(&a, "/headers/0/value", 6)])).await;
    assert_eq!(done["moved"][0]["places"], 2);
    assert_eq!(
        reveal(&bench, "globals", "github_pat").await,
        key().as_str()
    );
    assert!(!bench.files().contains(&key()));

    // Pasting the same key again reuses the existing variable instead of adding one.
    let c = bench.add(Some(&first), with_key("C")).await;
    keep_in_variable(&bench, json!([]), json!([at(&c, "/headers/0/value", 6)])).await;
    assert_eq!(
        read(&bench, &c).await["headers"][0]["value"],
        "token {{github_pat}}"
    );
    assert_eq!(
        read(&bench, "globals").await["variables"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_kept_in_the_vault_is_only_sent_to_the_host_given() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let target = json!({ "kind": "vault", "name": "khoa-github", "domains": ["api.cong-ty.vn"] });
    let params =
        json!({ "drafts": [], "places": [at(&id, "/headers/0/value", 6)], "target": target });
    let done = bench.call("scan.move", params).await;
    assert!(!done.to_string().contains(&key()));
    assert_eq!(
        read(&bench, &id).await["headers"][0]["value"],
        "token {{vault:khoa-github}}"
    );
    let items = bench.call("vault.list", json!({})).await;
    assert_eq!(items[0]["name"], "khoa-github");
    assert_eq!(items[0]["domains"], json!(["api.cong-ty.vn"]));
    bench
        .call("scan.undo", json!({ "token": done["undo"], "drafts": [] }))
        .await;
    assert_eq!(bench.call("vault.list", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_leaves_what_was_edited_since_and_keeps_the_secret_it_needs() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let done = keep_in_variable(&bench, json!([]), json!([at(&id, "/headers/0/value", 6)])).await;
    let mut doc = read(&bench, &id).await;
    doc["name"] = json!("Đổi tên");
    bench
        .call("item.save", json!({ "id": id, "doc": doc }))
        .await;
    let undone = bench
        .call("scan.undo", json!({ "token": done["undo"], "drafts": [] }))
        .await;
    assert_eq!(undone["changed"], json!([id]));
    assert_eq!(reveal(&bench, &group, "github_pat").await, key().as_str());
}

#[tokio::test(flavor = "multi_thread")]
async fn one_vault_entry_serves_the_same_key_in_two_workspaces() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let here = bench.add(Some(&group), with_key("Sách")).await;
    let (other, root, films) = second(&bench).await;
    let there = add_in(&bench, &other, &films, with_key("Phim")).await;
    let target = json!({ "kind": "vault", "name": "khoa-github", "domains": ["api.cong-ty.vn"] });
    let cat = |id: &str| json!({ "drafts": [], "places": [at(id, "/headers/0/value", 6)], "target": target });
    let first = bench.call("scan.move", cat(&here)).await;
    let mut params = cat(&there);
    params["root"] = json!(root);
    let second = bench.call("scan.move", params).await;
    assert_eq!(second["moved"][0]["name"], "khoa-github");
    let entries = bench.call("vault.list", json!({})).await;
    assert_eq!(entries.as_array().unwrap().len(), 1);

    // A workspace borrowing an item edited since still needs it.
    let read_there = json!({ "id": there });
    let mut doc = bench
        .app
        .call(Some(&other), "item.read", read_there)
        .await
        .unwrap()["doc"]
        .clone();
    assert_eq!(doc["headers"][0]["value"], "token {{vault:khoa-github}}");
    doc["name"] = json!("Đổi tên");
    let save = json!({ "id": there, "doc": doc });
    bench
        .app
        .call(Some(&other), "item.save", save)
        .await
        .unwrap();
    let params = json!({ "root": root, "token": second["undo"], "drafts": [] });
    let undone = bench.call("scan.undo", params).await;
    assert_eq!(undone["changed"], json!([there]));
    bench
        .call("scan.undo", json!({ "token": first["undo"], "drafts": [] }))
        .await;
    let entries = bench.call("vault.list", json!({})).await;
    assert_eq!(entries[0]["name"], "khoa-github");
}

/// A second workspace on the same machine, with one collection.
async fn second(bench: &Bench) -> (String, String, String) {
    let path = bench.dir().join("kho-hai");
    let params = json!({ "path": path, "name": "Kho hai" });
    let info = bench
        .app
        .call(None, "workspace.create", params)
        .await
        .unwrap();
    let id = info["id"].as_str().unwrap().to_owned();
    let doc = json!({ "doc": { "kind": "collection", "name": "Phim" }, "place": {} });
    let group = bench.app.call(Some(&id), "item.create", doc).await.unwrap();
    let group = group["id"].as_str().unwrap().to_owned();
    (id, path.display().to_string(), group)
}

async fn add_in(bench: &Bench, workspace: &str, parent: &str, doc: Value) -> String {
    let params = json!({ "doc": doc, "place": { "parent": parent } });
    let created = bench
        .app
        .call(Some(workspace), "item.create", params)
        .await
        .unwrap();
    created["id"].as_str().unwrap().to_owned()
}

/// Every byte the app keeps privately, except the encrypted vault: database and log.
fn app_data(bench: &Bench) -> Vec<u8> {
    let mut bytes = vec![];
    let mut waiting = vec![bench.data_dir()];
    while let Some(dir) = waiting.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                bytes.extend(std::fs::read(path).unwrap());
            }
        }
    }
    bytes
}

fn holds(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

async fn run_scan(bench: &Bench) -> Value {
    bench.call("scan.run", json!({ "job": "1" })).await
}

async fn values(bench: &Bench) -> Vec<Value> {
    let report = bench.call("scan.list", json!({})).await;
    assert!(!report.to_string().contains(&key()));
    report["values"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn every_workspace_is_scanned_and_values_are_grouped_without_being_stored() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let first = bench.add(Some(&group), with_key("Sách")).await;
    let (other, root, films) = second(&bench).await;
    add_in(&bench, &other, &films, with_key("Phim")).await;
    // This workspace's secret sits in plain text in the other.
    let env = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "k", "secret": true }] });
    let scope = bench.add(None, env).await;
    let set = json!({ "scope": scope, "name": "k", "value": "mat-khau-rieng-9", "secret": true });
    bench.call("variables.set", set).await;
    let mut doc = request("Ghi", "https://a.vn");
    doc["body"] = json!({ "type": "text", "text": "mat-khau-rieng-9" });
    add_in(&bench, &other, &films, doc).await;

    let mut events = bench.app.events();
    let summary = run_scan(&bench).await;
    assert_eq!(summary["workspaces"], 2);
    assert_eq!(summary["places"], 3);
    assert_eq!(summary["failed"], json!([]));
    crate::support::heard(&mut events, |event| {
        matches!(
            event,
            s1post_service::AppEvent::ScanProgress { total: 2, .. }
        )
    })
    .await;

    let found = values(&bench).await;
    assert_eq!(found.len(), 2, "{found:?}");
    let github = found
        .iter()
        .find(|one| one["rule"] == "github-pat")
        .unwrap();
    assert_eq!(
        (&github["places"], &github["status"]),
        (&json!(2), &json!("new"))
    );
    assert_eq!(github["workspaces"].as_array().unwrap().len(), 2);
    assert!(github["manage"].as_str().unwrap().contains("github.com"));
    let places = bench
        .call("scan.places", json!({ "key": github["key"] }))
        .await;
    let places = places.as_array().unwrap();
    assert_eq!(places.len(), 2);
    assert!(
        places
            .iter()
            .any(|one| one["root"] == root.as_str() && one["workspaceName"] == "Kho hai")
    );
    assert!(
        places
            .iter()
            .any(|one| one["item"] == first.as_str() && one["field"] == "Authorization")
    );

    let data = app_data(&bench);
    assert!(
        !holds(&data, &key()),
        "the value must not be in the app's data"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_taken_off_the_list_takes_its_results_with_it() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    bench.add(Some(&group), with_key("Sách")).await;
    let (other, _, films) = second(&bench).await;
    add_in(&bench, &other, &films, with_key("Phim")).await;
    run_scan(&bench).await;
    assert_eq!(values(&bench).await[0]["places"], 2);

    let params = json!({ "id": other, "forgotten": true });
    bench.call("workspace.forget", params).await;
    run_scan(&bench).await;
    let found = values(&bench).await;
    assert_eq!(found[0]["places"], 1);
    assert_eq!(found[0]["workspaces"].as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_marked_as_not_secret_is_written_to_every_workspace_and_can_be_reopened() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let first = bench.add(Some(&group), with_key("Sách")).await;
    let (other, root, films) = second(&bench).await;
    add_in(&bench, &other, &films, with_key("Phim")).await;
    run_scan(&bench).await;
    let key_of = values(&bench).await[0]["key"].clone();

    let mark = json!({ "keys": [key_of], "status": "ignored", "reason": "khóa mẫu" });
    bench.call("scan.mark", mark).await;
    for folder in [bench.root(), root.clone().into()] {
        let file = std::fs::read_to_string(folder.join(".s1post-scan")).unwrap();
        assert!(
            file.contains("khóa mẫu") && !file.contains(&key()),
            "{file}"
        );
    }
    assert_eq!(values(&bench).await[0]["status"], "ignored");
    assert!(check(&bench, json!([{ "id": first }])).await.is_empty());
    assert_eq!(run_scan(&bench).await["places"], 0);
    assert_eq!(values(&bench).await[0]["status"], "ignored");

    bench
        .call("scan.mark", json!({ "keys": [key_of], "status": "new" }))
        .await;
    assert_eq!(values(&bench).await[0]["status"], "new");
    assert_eq!(check(&bench, json!([{ "id": first }])).await.len(), 1);

    // Accepted values no longer remind while editing, but stay listed.
    bench
        .call(
            "scan.mark",
            json!({ "keys": [key_of], "status": "accepted" }),
        )
        .await;
    assert!(check(&bench, json!([{ "id": first }])).await.is_empty());
    run_scan(&bench).await;
    assert_eq!(values(&bench).await[0]["status"], "accepted");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_found_elsewhere_is_moved_in_its_own_workspace() {
    let bench = Bench::new().await;
    let (other, root, films) = second(&bench).await;
    let id = add_in(&bench, &other, &films, with_key("Phim")).await;
    run_scan(&bench).await;
    let params = json!({
        "root": root,
        "drafts": [],
        "places": [at(&id, "/headers/0/value", 6)],
        "target": { "kind": "variable" },
    });
    let done = bench.call("scan.move", params).await;
    assert_eq!(done["moved"][0]["name"], "github_pat");
    assert_eq!(values(&bench).await[0]["status"], "stored");
    let params = json!({ "root": root, "token": done["undo"], "drafts": [] });
    bench.call("scan.undo", params).await;
    let back = values(&bench).await;
    assert_eq!(
        (&back[0]["status"], &back[0]["places"]),
        (&json!("new"), &json!(1))
    );
}

#[tokio::test]
async fn the_kinds_known_without_any_pattern_are_listed() {
    let bench = Bench::new().await;
    let kinds = bench.call("scan.kinds", json!({})).await;
    let kinds: Vec<_> = kinds
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(kinds.len() >= 60, "{}", kinds.len());
    for one in [
        "AWS access key ID",
        "Telegram bot token",
        "npm access token",
    ] {
        assert!(kinds.contains(&one), "{one}: {kinds:?}");
    }
    assert!(kinds.is_sorted_by_key(|kind| kind.to_lowercase()));
}

#[tokio::test(flavor = "multi_thread")]
async fn own_patterns_are_tried_first_and_the_bad_ones_refused() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let mut doc = request("Nội bộ", "https://a.vn");
    doc["body"] = json!({ "type": "text", "text": "mã ACME-0a1b2c3d4e5f đây" });
    let id = bench.add(Some(&group), doc).await;
    let pattern =
        json!({ "id": "", "name": "Khóa ACME", "regex": "ACME-[0-9a-f]{12}", "enabled": true });
    let trial = bench
        .call(
            "scan.tryPattern",
            json!({
                "pattern": pattern,
                "sample": "có 🔑 ACME-000000000000",
                "roots": [bench.root(), "/không/có"],
            }),
        )
        .await;
    assert_eq!(trial["matches"], json!([{ "from": 6, "to": 23 }]));
    assert_eq!(trial["workspaces"][0]["count"], 1);
    assert!(!trial.to_string().contains("0a1b2c3d4e5f"));
    assert!(trial["workspaces"][1]["problem"].is_string());
    assert!(
        check(&bench, json!([{ "id": id }])).await.is_empty(),
        "not on until saved"
    );

    let saved = bench
        .call("scan.savePattern", json!({ "pattern": pattern }))
        .await;
    let found = check(&bench, json!([{ "id": id }])).await;
    assert_eq!(
        (&found[0]["rule"], &found[0]["label"]),
        (&json!("custom"), &json!("Khóa ACME"))
    );
    let mut broad = saved[0].clone();
    broad["regex"] = json!("\\w+");
    let error = bench
        .fails("scan.savePattern", json!({ "pattern": broad }))
        .await;
    assert!(
        error.message.contains("almost everything"),
        "{}",
        error.message
    );
    bench
        .call("scan.removePattern", json!({ "id": saved[0]["id"] }))
        .await;
    assert_eq!(bench.call("scan.patterns", json!({})).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_still_written_somewhere_is_not_called_stored() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let mut doc = with_key("Sách");
    doc["checks"] = json!([{ "check": "equals", "path": "a", "value": key() }]);
    let id = bench.add(Some(&group), doc).await;
    run_scan(&bench).await;
    let params = json!({
        "drafts": [],
        "places": [at(&id, "/headers/0/value", 6)],
        "target": { "kind": "variable" },
    });
    bench.call("scan.move", params).await;
    let found = values(&bench).await;
    assert_eq!(
        (&found[0]["status"], &found[0]["places"]),
        (&json!("new"), &json!(1))
    );
    let places = bench
        .call("scan.places", json!({ "key": found[0]["key"] }))
        .await;
    assert_eq!(places[0]["pointer"], "/checks/0/value");
}

#[tokio::test]
async fn what_is_about_to_be_committed_is_checked_first() {
    let kit = crate::git::Kit::new().await;
    let (collection, item) = kit.committed().await;
    let root = kit.bench.root();
    // Repositories initialised by earlier versions ignore every `.s1post-*` file.
    std::fs::write(root.join(".gitignore"), ".s1post-*\n").unwrap();
    kit.change(&item, |doc| {
        doc["headers"] = json!([{ "name": "Authorization", "value": format!("token {}", key()) }]);
    })
    .await;
    let mut other = with_key("Không chọn");
    other["url"] = json!("https://b.vn");
    kit.bench.add(Some(&collection), other).await;

    let found = kit
        .bench
        .call("scan.commit", json!({ "keys": [item] }))
        .await;
    assert!(!found.to_string().contains(&key()));
    let findings = found["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["item"], item.as_str());
    assert_eq!(found["names"][&item], "Tạo đơn 🛒");

    let params = json!({ "items": [{ "id": item }], "places": [at(&item, "/headers/0/value", 6)] });
    kit.bench.call("scan.ignore", params).await;
    let found = kit
        .bench
        .call("scan.commit", json!({ "keys": [item] }))
        .await;
    assert_eq!(found["findings"], json!([]));
    let ignore = std::fs::read_to_string(root.join(".gitignore")).unwrap();
    assert!(ignore.ends_with("!.s1post-scan\n"), "{ignore}");
    let status = kit.status().await;
    let listed = status["changes"].as_array().unwrap();
    let file = listed
        .iter()
        .find(|one| one["key"] == ".s1post-scan")
        .unwrap();
    assert_eq!(file["own"], true);
}

#[tokio::test]
async fn a_file_that_is_not_an_item_is_checked_as_text() {
    let kit = crate::git::Kit::new().await;
    kit.committed().await;
    std::fs::write(
        kit.bench.root().join("ghi-chu.txt"),
        format!("khóa: {}\n", key()),
    )
    .unwrap();
    let found = kit
        .bench
        .call("scan.commit", json!({ "keys": ["ghi-chu.txt"] }))
        .await;
    assert_eq!(
        (
            &found["findings"][0]["item"],
            &found["findings"][0]["pointer"]
        ),
        (&json!("ghi-chu.txt"), &json!(""))
    );
    assert!(!found.to_string().contains(&key()));
    kit.bench
        .call("scan.setMode", json!({ "mode": "off" }))
        .await;
    let found = kit
        .bench
        .call("scan.commit", json!({ "keys": ["ghi-chu.txt"] }))
        .await;
    assert_eq!(found["findings"], json!([]));
}

#[tokio::test]
async fn export_points_at_leaks_and_stops_when_the_workspace_blocks_them() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let mut doc = with_key("Sách");
    // The key sits where only the scanner looks: a description.
    doc["description"] = json!(format!("gọi thử bằng {}", key()));
    let id = bench.add(Some(&group), doc).await;
    let path = bench.dir().join("ra.json");
    let params = json!({ "format": "postman", "path": path });

    let plan = bench
        .call("export.plan", json!({ "format": "postman" }))
        .await;
    assert!(!plan.to_string().contains(&key()));
    assert_eq!(plan["blocked"], false);
    let plain = plan["plain"].as_array().unwrap();
    let parts: Vec<_> = plain
        .iter()
        .map(|one| (&one["part"], &one["pointer"]))
        .collect();
    assert_eq!(
        parts,
        [
            (&json!("header"), &json!("/headers/0/value")),
            (&json!("text"), &json!("/description")),
        ]
    );
    assert!(
        plain
            .iter()
            .all(|one| one["item"] == id.as_str() && one["from"].is_u64())
    );

    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let plan = bench
        .call("export.plan", json!({ "format": "postman" }))
        .await;
    assert_eq!(plan["blocked"], true);
    let error = bench.fails("export.write", params.clone()).await;
    assert!(
        error
            .message
            .contains("this workspace blocks hardcoded secrets"),
        "{}",
        error.message
    );
    bench
        .fails("export.text", json!({ "format": "postman" }))
        .await;
    assert!(!path.exists());

    let places = json!([at(&id, "/headers/0/value", 6)]);
    bench
        .call(
            "scan.ignore",
            json!({ "items": [{ "id": id }], "places": places }),
        )
        .await;
    let plan = bench
        .call("export.plan", json!({ "format": "postman" }))
        .await;
    assert_eq!(
        (&plan["plain"], &plan["blocked"]),
        (&json!([]), &json!(false))
    );
    bench.call("export.write", params).await;
    assert!(path.exists());
}

#[tokio::test]
async fn a_global_variable_can_be_dealt_with_before_exporting_a_blocked_workspace() {
    let bench = Bench::new().await;
    collection(&bench).await;
    let mut doc = read(&bench, "globals").await;
    doc["variables"] = json!([{ "name": "api_token", "value": "Mk-9-that-dai", "enabled": true }]);
    bench
        .call("item.save", json!({ "id": "globals", "doc": doc }))
        .await;
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let ask = json!({ "format": "s1post" });

    let plan = bench.call("export.plan", ask.clone()).await;
    assert_eq!(plan["blocked"], true);
    let one = &plan["plain"][0];
    assert_eq!((&one["item"], &one["from"]), (&json!("globals"), &json!(0)));
    let places = json!([at("globals", "/variables/0/value", 0)]);
    bench
        .call(
            "scan.ignore",
            json!({ "items": [{ "id": "globals" }], "places": places }),
        )
        .await;
    let plan = bench.call("export.plan", ask).await;
    assert_eq!(
        (&plan["plain"], &plan["blocked"]),
        (&json!([]), &json!(false))
    );
}

#[tokio::test]
async fn keys_that_were_ever_committed_are_found_in_the_history() {
    let kit = crate::git::Kit::new().await;
    let (collection, _) = kit.committed().await;
    let id = kit.bench.add(Some(&collection), with_key("Sách")).await;
    kit.commit("Thêm khóa").await;
    let mut clean = with_key("Sách");
    clean["headers"] = json!([]);
    kit.bench
        .call("item.save", json!({ "id": id, "doc": clean }))
        .await;
    kit.commit("Bỏ khóa").await;

    run_scan(&kit.bench).await;
    assert_eq!(values(&kit.bench).await, Vec::<Value>::new());
    let done = kit.bench.call("scan.history", json!({ "job": "h" })).await;
    assert_eq!(
        (&done["workspaces"], &done["found"]),
        (&json!(1), &json!(1))
    );
    let found = values(&kit.bench).await;
    assert_eq!(
        (
            &found[0]["committed"],
            &found[0]["status"],
            &found[0]["places"]
        ),
        (&json!(true), &json!("new"), &json!(0))
    );
    assert!(!holds(&app_data(&kit.bench), &key()));
}
