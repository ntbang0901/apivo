//! Writing workspace data to files.

use std::{collections::BTreeMap, fs, io::Read, path::Path};

use s1post_service::ErrorCode;
use serde_json::{Value, json};

use crate::support::Bench;

mod edges;
mod http;

const TOKEN: &str = "bi-mat-token-7Qk2";
const PIN: &str = "bi-mat-pin-93xa";

struct Shop {
    bench: Bench,
    collection: String,
    folder: String,
    order: String,
    environment: String,
}

async fn shop() -> Shop {
    let bench = Bench::new().await;
    let collection = bench
        .add(
            None,
            json!({
                "kind": "collection",
                "name": "Cửa hàng 😀",
                "auth": { "type": "bearer", "token": "{{token}}" },
                "variables": [
                    { "name": "base", "value": "http://a.test" },
                    { "name": "token", "secret": true },
                ],
                "scripts": { "beforeRequest": "// đầu tiên" },
            }),
        )
        .await;
    let folder = bench
        .add(
            Some(&collection),
            json!({ "kind": "folder", "name": "Đơn" }),
        )
        .await;
    let order = bench
        .add(
            Some(&folder),
            json!({
                "kind": "request", "name": "Tạo đơn", "method": "POST",
                "url": "{{base}}/orders",
                "headers": [{ "name": "X-Api-Key", "value": "viet-thang-5555" }],
            }),
        )
        .await;
    bench
        .add(
            Some(&collection),
            json!({ "kind": "request", "name": "Xem", "method": "GET", "url": "{{base}}/x" }),
        )
        .await;
    let environment = bench
        .add(
            None,
            json!({
                "kind": "environment", "name": "Thử",
                "variables": [
                    { "name": "host", "value": "chung" },
                    { "name": "pin", "secret": true },
                ],
            }),
        )
        .await;
    for (scope, name, value, secret) in [
        (&collection, "token", TOKEN, true),
        (&environment, "pin", PIN, true),
        (&environment, "host", "rieng", false),
    ] {
        let params = json!({ "scope": scope, "name": name, "value": value, "secret": secret });
        bench.call("variables.set", params).await;
    }
    Shop {
        bench,
        collection,
        folder,
        order,
        environment,
    }
}

fn postman(items: &[&str]) -> Value {
    json!({ "items": items, "format": "postman" })
}

fn with(mut selection: Value, extra: Value) -> Value {
    let fields = extra.as_object().unwrap().clone();
    selection.as_object_mut().unwrap().extend(fields);
    selection
}

/// The text of every file in a directory, by path.
fn folder_files(root: &Path) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut waiting = vec![root.to_owned()];
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                let name = path.strip_prefix(root).unwrap();
                let text = fs::read_to_string(&path).unwrap();
                found.insert(name.to_string_lossy().into_owned(), text);
            }
        }
    }
    found
}

fn zip_files(path: &Path) -> BTreeMap<String, String> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            let mut text = String::new();
            file.read_to_string(&mut text).unwrap();
            (file.name().unwrap().into_owned(), text)
        })
        .collect()
}

async fn write(bench: &Bench, selection: Value, path: &Path, extra: Value) -> Value {
    let params = with(with(selection, json!({ "path": path })), extra);
    bench.call("export.write", params).await
}

#[tokio::test(flavor = "multi_thread")]
async fn secrets_and_values_of_this_machine_stay_behind_unless_asked_for() {
    let shop = shop().await;
    let both = postman(&[&shop.collection, &shop.environment]);
    let plan = shop.bench.call("export.plan", both.clone()).await;
    assert_eq!(
        plan["secrets"],
        json!([
            { "item": shop.collection, "name": "Cửa hàng 😀", "variables": ["token"] },
            { "item": shop.environment, "name": "Thử", "variables": ["pin"] },
        ])
    );
    assert_eq!(plan["localValues"], 1);
    assert_eq!(plan["isText"], false);
    let names: Vec<&str> = plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Cửa hàng 😀.postman_collection.json",
            "Thử.postman_environment.json"
        ]
    );
    for secret in [TOKEN, PIN] {
        assert!(!plan.to_string().contains(secret));
    }

    let out = shop.bench.dir().join("ra");
    fs::create_dir(&out).unwrap();
    let done = write(&shop.bench, both.clone(), &out, json!({})).await;
    assert_eq!(done["clashes"], json!([]));
    let text = folder_files(&out).into_values().collect::<String>();
    assert!(!text.contains(TOKEN) && !text.contains(PIN) && !text.contains("rieng"));
    assert!(text.contains("chung"));

    let all = with(both, json!({ "secrets": true, "localValues": true }));
    write(&shop.bench, all, &out, json!({ "overwrite": true })).await;
    let text = folder_files(&out).into_values().collect::<String>();
    assert!(text.contains(TOKEN) && text.contains(PIN) && text.contains("rieng"));
}

#[tokio::test(flavor = "multi_thread")]
async fn files_already_there_are_named_before_anything_is_replaced() {
    let shop = shop().await;
    let both = postman(&[&shop.collection, &shop.environment]);
    let out = shop.bench.dir().join("ra");
    fs::create_dir(&out).unwrap();
    let old = out.join("Thử.postman_environment.json");
    fs::write(&old, "của người dùng").unwrap();
    let done = write(&shop.bench, both.clone(), &out, json!({})).await;
    assert_eq!(done["clashes"], json!(["Thử.postman_environment.json"]));
    assert_eq!(folder_files(&out).len(), 1);
    assert_eq!(fs::read_to_string(&old).unwrap(), "của người dùng");

    let done = write(
        &shop.bench,
        both.clone(),
        &out,
        json!({ "overwrite": true }),
    )
    .await;
    assert_eq!(done["clashes"], json!([]));
    // Leaves no temporary file.
    assert_eq!(folder_files(&out).len(), 2);

    let zip = out.join("tat-ca.zip");
    write(&shop.bench, both.clone(), &zip, json!({ "asZip": true })).await;
    assert_eq!(zip_files(&zip).len(), 2);
    let first = fs::read(&zip).unwrap();
    let done = write(&shop.bench, both.clone(), &zip, json!({ "asZip": true })).await;
    assert_eq!(done["clashes"], json!(["tat-ca.zip"]));
    let again = json!({ "asZip": true, "overwrite": true });
    write(&shop.bench, both, &zip, again).await;
    assert_eq!(fs::read(&zip).unwrap(), first);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_with_secrets_is_not_saved_inside_the_workspace() {
    let shop = shop().await;
    let inside = shop.bench.root().join("cua-hang.json");
    let selection = with(postman(&[&shop.collection]), json!({ "secrets": true }));
    let params = with(selection, json!({ "path": inside }));
    let error = shop.bench.fails("export.write", params).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(error.message.contains("Git"), "{}", error.message);
    assert!(!inside.exists());

    write(
        &shop.bench,
        postman(&[&shop.collection]),
        &inside,
        json!({}),
    )
    .await;
    assert!(inside.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn one_request_takes_along_what_it_inherits() {
    let shop = shop().await;
    let text = shop
        .bench
        .call("export.text", postman(&[&shop.order]))
        .await;
    let written: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
    assert_eq!(written["info"]["name"], "Cửa hàng 😀 - Tạo đơn");
    // A different ID from the original, so reimporting into Postman does not overwrite the whole
    // collection.
    assert_ne!(written["info"]["_postman_id"], json!(shop.collection));
    assert_eq!(written["auth"]["type"], "bearer");
    assert_eq!(written["variable"][0]["key"], "base");
    assert!(
        written["event"][0]["script"]
            .to_string()
            .contains("đầu tiên")
    );
    assert_eq!(written["item"].as_array().unwrap().len(), 1);
    assert_eq!(written["item"][0]["item"][0]["name"], "Tạo đơn");

    let both = postman(&[&shop.folder, &shop.order]);
    let text = shop.bench.call("export.text", both).await;
    let written: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
    assert_eq!(written["item"].as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_of_a_collection_still_points_at_the_real_one() {
    let shop = shop().await;
    let params = json!({ "id": shop.collection });
    let mut doc = shop.bench.call("item.read", params).await["doc"].clone();
    doc["headers"] = json!([{ "name": "Authorization", "value": "Bearer viet-thang-9999" }]);
    let save = json!({ "id": shop.collection, "doc": doc });
    shop.bench.call("item.save", save).await;
    let plan = shop
        .bench
        .call("export.plan", postman(&[&shop.folder]))
        .await;
    let collection = json!(shop.collection);
    for list in ["omissions", "plain"] {
        let first = &plan[list][0];
        assert_eq!(first["item"], collection, "{plan}");
        assert_eq!(first["name"], "Cửa hàng 😀", "{plan}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn passwords_typed_straight_into_a_request_are_pointed_at_without_being_shown() {
    let shop = shop().await;
    let login = shop
        .bench
        .add(
            Some(&shop.folder),
            json!({
                "kind": "request", "name": "Đăng nhập", "method": "POST",
                "url": "http://an:mk-trong-url@a.test/login",
                "auth": { "type": "basic", "username": "an", "password": "mk-xac-thuc" },
                "params": [{ "name": "access_token", "value": "mk-tham-so" }],
                "body": { "type": "json", "text": "{\"password\": \"mk-trong-body\"}" },
                "examples": [{
                    "id": "v", "name": "Được", "response": { "status": 200 },
                    "request": {
                        "method": "POST",
                        "url": "http://a.test/login?api_key=mk-trong-vi-du",
                        "body": { "type": "json", "text": "{\"password\": \"mk-da-gui\"}" },
                    },
                }],
            }),
        )
        .await;
    shop.bench
        .call(
            "variables.set",
            json!({ "scope": shop.environment, "name": "host", "value": "x", "secret": false }),
        )
        .await;
    let plan = shop
        .bench
        .call("export.plan", postman(&[&shop.collection]))
        .await;
    let found: Vec<(&str, &str)> = plan["plain"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["item"].as_str().unwrap(),
                one["pointer"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (shop.order.as_str(), "/headers/0/value"),
            (login.as_str(), "/auth/password"),
            (login.as_str(), "/url"),
            (login.as_str(), "/params/0/value"),
            (login.as_str(), "/body/text"),
            (login.as_str(), "/examples/0/request/url"),
            (login.as_str(), "/examples/0/request/body/text"),
        ]
    );
    assert_eq!(plan["plain"][0]["name"], "Cửa hàng 😀 / Đơn / Tạo đơn");
    let text = plan.to_string();
    for secret in ["viet-thang", "mk-"] {
        assert!(!text.contains(secret), "{text}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_check_expects_of_a_secret_field_is_pointed_at_too() {
    let shop = shop().await;
    let rows = json!([
        { "check": "json", "path": "$.token", "is": "equals", "value": "mk-mong-doi" },
        { "check": "json", "path": "$.token", "is": "type", "value": "string" },
        { "check": "status", "is": "equals", "value": "200" },
        { "check": "body", "is": "contains", "value": TOKEN },
        { "check": "json", "path": "$.token", "is": "equals", "value": "{{token}}" },
    ]);
    let login = shop
        .bench
        .add(
            Some(&shop.folder),
            json!({ "kind": "request", "name": "Đăng nhập", "url": "a.test", "checks": rows }),
        )
        .await;
    let postman = shop.bench.call("export.plan", postman(&[&login])).await;
    let expected = [
        (login.as_str(), "/checks/0/value"),
        (login.as_str(), "/checks/3/value"),
    ];
    assert_eq!(pointed(&postman), expected, "{postman}");
    assert_eq!(postman["plain"][0]["part"], "check");
    let text = postman.to_string();
    assert!(!text.contains("mk-") && !text.contains(TOKEN), "{text}");
}

fn pointed(plan: &Value) -> Vec<(&str, &str)> {
    let list = plan["plain"].as_array().unwrap().iter();
    list.map(|one| {
        let pointer = one["pointer"].as_str().unwrap();
        (one["item"].as_str().unwrap(), pointer)
    })
    .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_of_something_left_out_is_still_recognised_when_typed_in() {
    let shop = shop().await;
    // The header name says nothing; only the value shows it is a secret of an unexported
    // environment.
    let call = shop
        .bench
        .add(
            Some(&shop.folder),
            json!({
                "kind": "request", "name": "Gọi", "method": "GET", "url": "{{base}}/x",
                "headers": [{ "name": "X-Ma", "value": PIN }],
            }),
        )
        .await;
    for secrets in [false, true] {
        let selection = with(postman(&[&call]), json!({ "secrets": secrets }));
        let plan = shop.bench.call("export.plan", selection).await;
        assert_eq!(pointed(&plan), [(call.as_str(), "/headers/0/value")]);
        assert!(!plan.to_string().contains(PIN));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_what_goes_into_the_file_is_listed_as_typed_in() {
    let shop = shop().await;
    let folder = json!({
        "kind": "folder", "name": "Kín",
        "scripts": { "beforeRequest": format!("// {PIN}") },
    });
    let folder = shop.bench.add(Some(&shop.collection), folder).await;
    let signed = shop
        .bench
        .add(
            Some(&folder),
            json!({
                "kind": "request", "name": "Ký", "method": "GET", "url": "http://a.test/x",
                "auth": { "type": "oauth1", "consumerSecret": "mk-ky-so" },
                "scripts": { "afterResponse": format!("// {PIN}") },
                "examples": [{
                    "id": "v", "name": "Được",
                    "response": { "status": 200, "body": "{\"password\": \"mk-vi-du\"}" },
                }],
            }),
        )
        .await;
    let token = shop
        .bench
        .add(
            Some(&folder),
            json!({
                "kind": "request", "name": "Vé", "method": "GET", "url": "http://a.test/y",
                "auth": { "type": "oauth2", "accessToken": "mk-ve", "clientSecret": "mk-khach" },
            }),
        )
        .await;

    let plan = shop.bench.call("export.plan", postman(&[&folder])).await;
    assert_eq!(
        pointed(&plan),
        [
            (folder.as_str(), "/scripts/beforeRequest"),
            (signed.as_str(), "/auth/consumerSecret"),
            (signed.as_str(), "/scripts/afterResponse"),
            (signed.as_str(), "/examples/0/response/body"),
            (token.as_str(), "/auth/accessToken"),
            (token.as_str(), "/auth/clientSecret"),
        ]
    );

    let http = json!({ "items": [folder], "format": "http" });
    let plan = shop.bench.call("export.plan", http).await;
    assert_eq!(
        pointed(&plan),
        [
            (signed.as_str(), "/scripts/afterResponse"),
            (token.as_str(), "/auth/accessToken"),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_file_and_unsaved_typing_are_reported() {
    let shop = shop().await;
    let path = shop
        .bench
        .call("item.read", json!({ "id": shop.order }))
        .await["path"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(&path, "kind: request\nurl: {{x}}/a\n").unwrap();
    shop.bench.call("workspace.reload", json!({})).await;
    let draft = json!({ "id": shop.collection, "draft": { "name": "chưa lưu" } });
    shop.bench.call("draft.save", draft).await;
    let plan = shop
        .bench
        .call("export.plan", postman(&[&shop.collection]))
        .await;
    let omitted = plan["omissions"].to_string();
    assert!(omitted.contains(r#""code":"broken""#), "{omitted}");
    assert_eq!(plan["unsaved"], json!(["Cửa hàng 😀"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_can_be_exported_and_imported_into_another_workspace() {
    let shop = shop().await;
    let mut doc = shop
        .bench
        .call("item.read", json!({ "id": "globals" }))
        .await["doc"]
        .clone();
    doc["variables"] = json!([{ "name": "chung", "value": "1" }]);
    let save = json!({ "id": "globals", "doc": doc });
    shop.bench.call("item.save", save).await;
    let other = Bench::new().await;
    let zip = shop.bench.dir().join("tat-ca.zip");
    let everything = json!({ "format": "postman" });
    write(&shop.bench, everything, &zip, json!({ "asZip": true })).await;
    bring(&other, &zip).await;
    let tree = other.call("workspace.tree", json!({})).await;
    assert_eq!(tree["collections"].as_array().unwrap().len(), 1);
    assert_eq!(tree["environments"].as_array().unwrap().len(), 1);
    let requests = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|node| node["kind"] == "request")
        .count();
    assert_eq!(requests, 2);
    let globals = other.call("item.read", json!({ "id": "globals" })).await;
    assert_eq!(globals["doc"]["variables"][0]["name"], "chung", "{globals}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_brings_back_everything_and_its_secrets_go_to_the_safe_place() {
    let shop = shop().await;
    let params = json!({ "scope": "globals", "name": "chung", "value": "1", "secret": false });
    shop.bench.call("variables.set", params).await;
    let zip = shop.bench.dir().join("sao-luu.zip");
    let backup = json!({ "format": "s1post", "secrets": true, "localValues": true });
    write(&shop.bench, backup.clone(), &zip, json!({})).await;
    assert!(zip_files(&zip).contains_key("globals.yaml"));

    let other = Bench::new().await;
    bring(&other, &zip).await;
    let tree = other.call("workspace.tree", json!({})).await;
    let named = |kind: &str| {
        let nodes = tree["nodes"].as_object().unwrap().values();
        let mut names: Vec<&str> = nodes
            .filter(|node| node["kind"] == kind)
            .map(|node| node["name"].as_str().unwrap())
            .collect();
        names.sort_unstable();
        names
    };
    assert_eq!(named("collection"), ["Cửa hàng 😀"]);
    assert_eq!(named("folder"), ["Đơn"]);
    assert_eq!(named("request"), ["Tạo đơn", "Xem"]);
    assert_eq!(tree["environments"].as_array().unwrap().len(), 1);
    let files = other.files();
    assert!(!files.contains(TOKEN) && !files.contains(PIN), "{files}");
    let environment = tree["environments"][0].clone();
    let value = other
        .call(
            "variables.reveal",
            json!({ "scope": environment, "name": "pin" }),
        )
        .await;
    assert_eq!(value, PIN);

    // Without choosing to write secrets the ZIP has none.
    let plain = shop.bench.dir().join("khong-bi-mat.zip");
    write(
        &shop.bench,
        json!({ "format": "s1post" }),
        &plain,
        json!({}),
    )
    .await;
    let text = zip_files(&plain).into_values().collect::<String>();
    assert!(!text.contains(TOKEN) && !text.contains(PIN));
}

/// Imports everything readable from a file, like pressing the main button of the preview dialog.
async fn bring(bench: &Bench, path: &Path) {
    let read = json!({ "id": "lần", "sources": [{ "type": "path", "path": path }] });
    let plan = bench.call("import.read", read).await;
    let choices: Vec<Value> = plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| {
            let add = |key: &str| {
                let count = file[key].as_array().map_or(0, Vec::len);
                vec!["add"; count]
            };
            json!({
                "file": file["id"],
                "collections": add("collections"),
                "environments": add("environments"),
                "globals": "missing",
            })
        })
        .collect();
    bench
        .call("import.apply", json!({ "id": "lần", "choices": choices }))
        .await;
}
