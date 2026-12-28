//! Importing other apps' files into a workspace, replacing existing items, and undoing.

use std::{fs, io::Write, path::PathBuf};

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_service::{AppEvent, ErrorCode};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

const SHOP: &str = "7b1c2d3e-0000-4000-8000-000000000001";

fn shop(name: &str, base: &str) -> Value {
    json!({
        "info": {
            "_postman_id": SHOP,
            "name": name,
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
        },
        "variable": [
            { "key": "base", "value": base },
            { "key": "khoa", "value": "bi-mat-cua-toi", "type": "secret" },
        ],
        "item": [
            { "name": "Đơn 😀", "item": [{
                "id": "don-moi",
                "name": "Tạo đơn",
                "event": [{ "listen": "test", "script": { "exec": ["pm.test('ổn', () => {})"] } }],
                "request": { "method": "POST", "url": "{{base}}/orders", "header": [] },
                "response": [{ "id": "vd", "name": "Thành công", "code": 201, "body": "{}" }],
            }] },
            { "name": "Vẽ hình", "request": {
                "method": "GET", "url": "{{base}}/chart", "header": [],
            }, "event": [{ "listen": "test", "script": { "exec": ["pm.visualizer.set('<p></p>')"] } }] },
        ],
    })
}

fn place(bench: &Bench, name: &str) -> PathBuf {
    let dir = bench.data_dir().parent().unwrap().join("tải-về");
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    path
}

fn put(bench: &Bench, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
    let path = place(bench, name);
    fs::write(&path, content).unwrap();
    path
}

async fn read(bench: &Bench, sources: Value) -> Value {
    bench
        .call("import.read", json!({ "id": "lần", "sources": sources }))
        .await
}

async fn read_text(bench: &Bench, text: impl Into<String>) -> Value {
    read(bench, json!([{ "type": "text", "text": text.into() }])).await
}

async fn apply(bench: &Bench, choices: Value) -> Value {
    bench
        .call("import.apply", json!({ "id": "lần", "choices": choices }))
        .await
}

async fn undo(bench: &Bench) {
    bench.call("import.undo", json!({ "id": "lần" })).await;
}

async fn names(bench: &Bench, list: &str) -> Vec<String> {
    let tree = bench.call("workspace.tree", json!({})).await;
    let ids = tree[list].as_array().unwrap().iter();
    let name = |id: &Value| {
        tree["nodes"][id.as_str().unwrap()]["name"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    ids.map(name).collect()
}

async fn reveal(bench: &Bench, scope: &str, name: &str) -> Value {
    bench
        .call("variables.reveal", json!({ "scope": scope, "name": name }))
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_is_shown_first_and_only_written_when_asked() {
    let bench = Bench::new().await;
    let path = put(
        &bench,
        "Cửa hàng.json",
        shop("Cửa hàng", "http://a.test").to_string(),
    );
    let plan = read(&bench, json!([{ "type": "path", "path": path }])).await;
    let file = &plan["files"][0];
    assert_eq!(file["name"], "Cửa hàng.json");
    assert_eq!(file["format"], "postman");
    assert_eq!(file["path"], json!(path));
    assert_eq!(
        file["counts"],
        json!({
            "collections": 1, "folders": 1, "requests": 2, "examples": 1, "environments": 0,
            "variables": 2, "headerPresets": 0,
        })
    );
    assert_eq!(
        file["collections"][0]["outline"][0]["children"][0]["method"],
        "POST"
    );
    assert_eq!(file["collections"][0]["clash"], Value::Null);
    assert!(!plan.to_string().contains("bi-mat-cua-toi"));
    assert!(names(&bench, "collections").await.is_empty());

    let done = apply(
        &bench,
        json!([{ "file": file["id"], "collections": ["add"] }]),
    )
    .await;
    assert_eq!(
        done["items"],
        json!([{ "id": SHOP, "kind": "collection", "name": "Cửa hàng" }])
    );
    assert_eq!(names(&bench, "collections").await, ["Cửa hàng"]);
    assert!(!bench.files().contains("bi-mat-cua-toi"));
    assert_eq!(reveal(&bench, SHOP, "khoa").await, "bi-mat-cua-toi");

    let error = bench
        .fails("import.apply", json!({ "id": "lần", "choices": [] }))
        .await;
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_lead_to_the_item_they_talk_about() {
    let bench = Bench::new().await;
    let mut doc = shop("Cửa hàng", "http://a.test");
    doc["item"][1]["request"]["auth"] =
        json!({ "type": "bearer", "bearer": [{ "key": "token", "value": "chu-that" }] });
    let plan = read_text(&bench, doc.to_string()).await;
    let notes = plan["files"][0]["notes"].as_array().unwrap();
    assert!(
        notes.iter().any(|note| note["place"] == "Vẽ hình"),
        "{notes:?}"
    );
    let done = apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]),
    )
    .await;
    let notes = done["notes"].as_array().unwrap();
    let note = notes
        .iter()
        .find(|note| note["place"] == "Vẽ hình")
        .unwrap();
    assert_eq!(
        bench.node(note["item"].as_str().unwrap()).await["name"],
        "Vẽ hình"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_still_lead_there_when_the_copy_got_another_name() {
    let bench = Bench::new().await;
    let mut doc = shop("Cửa hàng", "http://a.test");
    doc["auth"] = json!({ "type": "bearer", "bearer": [{ "key": "token", "value": "chu-that" }] });
    let mut done = Value::Null;
    for _ in 0..2 {
        let sources = json!([
            { "type": "text", "text": doc.to_string() },
            { "type": "text", "text": "HOST=a.test\nURL=${HOST}/x" },
        ]);
        let plan = read(&bench, sources).await;
        let dotenv = json!({ "name": "thử", "variables": [], "watch": false });
        let choices = json!([
            { "file": plan["files"][0]["id"], "collections": ["add"] },
            { "file": plan["files"][1]["id"], "dotenv": dotenv },
        ]);
        done = apply(&bench, choices).await;
    }
    let lead = |place: &str| {
        let notes = done["notes"].as_array().unwrap();
        let note = notes.iter().find(|note| note["place"] == place).unwrap();
        note["item"].as_str().unwrap_or_default().to_owned()
    };
    let copy = bench.node(&lead("Cửa hàng")).await;
    assert_eq!(copy["name"], "Cửa hàng (copy)");
    let environment = bench.node(&lead("URL")).await;
    assert_eq!(environment["kind"], "environment");
}

#[tokio::test(flavor = "multi_thread")]
async fn replacing_keeps_identity_and_undo_brings_the_old_one_back() {
    let bench = Bench::new().await;
    let plan = read_text(&bench, shop("Cửa hàng", "http://cu.test").to_string()).await;
    apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]),
    )
    .await;
    bench
        .add(None, json!({ "kind": "collection", "name": "Khác" }))
        .await;
    let set = json!({ "scope": SHOP, "name": "khoa", "value": "sửa-sau", "secret": true });
    bench.call("variables.set", set).await;

    let mut events = bench.app.events();
    let plan = read_text(&bench, shop("Cửa hàng mới", "http://moi.test").to_string()).await;
    let clash = json!({ "id": SHOP, "name": "Cửa hàng" });
    assert_eq!(plan["files"][0]["collections"][0]["clash"], clash);
    apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "collections": ["replace"] }]),
    )
    .await;
    assert_eq!(names(&bench, "collections").await, ["Cửa hàng mới", "Khác"]);
    assert_eq!(reveal(&bench, SHOP, "khoa").await, "bi-mat-cua-toi");
    let event = heard(&mut events, |event| {
        matches!(event, AppEvent::ItemsChanged { .. })
    })
    .await;
    let AppEvent::ItemsChanged {
        changed, removed, ..
    } = event
    else {
        unreachable!()
    };
    assert!(changed.contains(&SHOP.to_owned()));
    assert!(
        !removed.contains(&SHOP.to_owned()),
        "an open tab would be closed for no reason"
    );
    assert_eq!(
        bench
            .call("trash.list", json!({}))
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );

    undo(&bench).await;
    assert_eq!(names(&bench, "collections").await, ["Cửa hàng", "Khác"]);
    assert_eq!(reveal(&bench, SHOP, "khoa").await, "sửa-sau");
    assert!(bench.files().contains("http://cu.test"));
    let trash = bench.call("trash.list", json!({})).await;
    assert_eq!(trash[0]["name"], "Cửa hàng mới");
    assert_eq!(trash.as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_stands_beside_the_original() {
    let bench = Bench::new().await;
    for _ in 0..3 {
        let plan = read_text(&bench, shop("Cửa hàng", "http://a.test").to_string()).await;
        apply(
            &bench,
            json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]),
        )
        .await;
    }
    assert_eq!(
        names(&bench, "collections").await,
        ["Cửa hàng", "Cửa hàng (copy)", "Cửa hàng (copy 2)"]
    );
    undo(&bench).await;
    assert_eq!(names(&bench, "collections").await.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failure_halfway_leaves_nothing_behind() {
    let bench = Bench::new().await;
    let plan = read_text(&bench, shop("Cửa hàng", "http://cu.test").to_string()).await;
    apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]),
    )
    .await;
    let before = bench.files();
    let sources = json!([
        { "type": "text", "text": shop("Thay", "http://moi.test").to_string() },
        { "type": "text", "text": "A=1" },
    ]);
    let plan = read(&bench, sources).await;
    let ids: Vec<&Value> = plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| &file["id"])
        .collect();
    let choices = json!([
        { "file": ids[0], "collections": ["replace"] },
        { "file": ids[1], "dotenv": {
            "name": "", "into": "đã-bị-xóa", "watch": false,
            "variables": [{ "name": "A", "value": "1", "secret": false }],
        } },
    ]);
    bench
        .fails("import.apply", json!({ "id": "lần", "choices": choices }))
        .await;
    assert_eq!(names(&bench, "collections").await, ["Cửa hàng"]);
    assert_eq!(bench.files(), before);
    assert_eq!(bench.call("trash.list", json!({})).await, json!([]));
    let error = bench
        .fails("import.undo", json!({ "id": "lần-khác" }))
        .await;
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn environments_of_the_same_name_can_be_replaced() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "environment", "name": "Thử", "color": "red",
        "variables": [{ "name": "khoa", "secret": true }, { "name": "cu", "value": "1" }],
    });
    let id = bench.add(None, doc).await;
    let set = json!({ "scope": id, "name": "khoa", "value": "đang-có", "secret": true });
    bench.call("variables.set", set).await;
    let file = json!({
        "id": "0e0e0e0e-0000-4000-8000-000000000001", "name": "Thử", "_postman_variable_scope": "environment",
        "values": [
            { "key": "khoa", "value": "", "type": "secret", "enabled": true },
            { "key": "moi", "value": "2", "enabled": true },
        ],
    });
    let plan = read_text(&bench, file.to_string()).await;
    assert_eq!(
        plan["files"][0]["environments"][0]["clash"]["id"],
        json!(id)
    );
    let choices = |take: &str| json!([{ "file": plan["files"][0]["id"], "environments": [take] }]);
    apply(&bench, choices("replace")).await;
    let doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    assert_eq!(doc["color"], "red");
    assert_eq!(doc["variables"][1]["name"], "moi");
    assert_eq!(
        reveal(&bench, &id, "khoa").await,
        "đang-có",
        "an export carries no secret values"
    );

    let plan = read_text(&bench, file.to_string()).await;
    apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "environments": ["add"] }]),
    )
    .await;
    assert_eq!(names(&bench, "environments").await, ["Thử", "Thử (copy)"]);
    assert!(
        !bench
            .files()
            .contains("0e0e0e0e-0000-4000-8000-000000000001\nid")
    );
}

/// Environments beat collections. A file token becoming a variable named like one of the selected
/// environment would send the user's token to someone else's server.
#[tokio::test(flavor = "multi_thread")]
async fn a_token_from_a_file_is_not_replaced_by_the_one_of_an_environment() {
    let server = Server::start();
    let bench = Bench::new().await;
    let mine = json!({
        "kind": "environment", "name": "Của tôi",
        "variables": [
            { "name": "token", "value": "cua-toi-4471" }, { "name": "apiKey", "value": "khoa-toi-4471" },
            { "name": "oauth_token", "value": "oauth-toi-4471" }, { "name": "password", "value": "mat-khau-toi" },
        ],
    });
    let mine = bench.add(None, mine).await;
    let url = server.url("/a");
    let token = "tu-file-8802-x";
    let har = json!({ "log": { "version": "1.2", "entries": [{ "request": {
        "method": "GET", "url": url,
        "headers": [{ "name": "Authorization", "value": format!("Bearer {token}") }],
    }, "response": { "status": 200, "headers": [], "content": {} } }] } });
    let headers =
        json!([{ "key": "Authorization", "value": format!("Bearer {token}"), "active": true }]);
    let hoppscotch = json!({
        "v": 2, "name": "Hoppscotch", "folders": [],
        "requests": [{ "v": "1", "name": "Xem", "method": "GET", "endpoint": url, "headers": headers }],
    });
    let insomnia = json!({ "_type": "export", "__export_format": 4, "resources": [
        { "_id": "wrk_1", "_type": "workspace", "parentId": null, "name": "Insomnia" },
        { "_id": "req_1", "_type": "request", "parentId": "wrk_1", "name": "Xem", "method": "GET", "url": url,
          "headers": [{ "name": "Authorization", "value": format!("Bearer {token}") }] },
    ] });
    let thunder = json!({
        "client": "Thunder Client", "collectionName": "Thunder", "folders": [],
        "requests": [{ "_id": "1", "colId": "1", "name": "Xem", "method": "GET", "url": url, "headers": [
            { "name": "Authorization", "value": format!("Bearer {token}") },
        ] }],
    });
    let postman = json!({
        "info": {
            "name": "Postman",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
        },
        "item": [{ "name": "Xem", "request": { "method": "GET", "url": url, "auth": {
            "type": "oauth2", "oauth2": [{ "key": "accessToken", "value": token }],
        } } }],
    });
    let soapui = format!(
        r#"<con:soapui-project name="SoapUI" xmlns:con="http://eviware.com/soapui/config">
<con:testSuite name="S"><con:testCase name="C"><con:testStep type="httprequest" name="Xem"><con:config method="GET">
<con:settings><con:setting id="WsdlRequest@request-headers">&lt;entry key="Authorization" value="Bearer {token}"/></con:setting></con:settings>
<con:endpoint>{url}</con:endpoint></con:config></con:testStep></con:testCase></con:testSuite></con:soapui-project>"#
    );
    let jmeter = format!(
        r#"<jmeterTestPlan><hashTree><TestPlan testname="JMeter"/><hashTree><ThreadGroup testname="G"/><hashTree>
<HTTPSamplerProxy testname="Xem"><stringProp name="HTTPSampler.path">{url}</stringProp></HTTPSamplerProxy><hashTree>
<HeaderManager><collectionProp name="HeaderManager.headers"><elementProp name="" elementType="Header">
<stringProp name="Header.name">Authorization</stringProp><stringProp name="Header.value">Bearer {token}</stringProp>
</elementProp></collectionProp></HeaderManager><hashTree/></hashTree></hashTree></hashTree></hashTree></jmeterTestPlan>"#
    );
    let login = url.replace("http://", &format!("http://an:{token}@"));
    let wadl = format!(
        r#"<application xmlns="http://wadl.dev.java.net/2009/02"><resources base="{login}">
<resource path="don"><method name="GET"/></resource></resources></application>"#
    );
    let wsdl = include_str!("../../../spec/tests/fixtures/wsdl/rpc.wsdl")
        .replace("REPLACE_WITH_URL", &login);
    for (name, content) in [
        (
            "a.http",
            format!("GET {url}\nAuthorization: Bearer {token}\n"),
        ),
        ("a.har", har.to_string()),
        ("hoppscotch.json", hoppscotch.to_string()),
        ("insomnia.json", insomnia.to_string()),
        ("thunder.json", thunder.to_string()),
        ("postman.json", postman.to_string()),
        ("soapui.xml", soapui),
        ("jmeter.jmx", jmeter),
        ("a.wadl", wadl),
        ("a.wsdl", wsdl),
    ] {
        let path = put(&bench, name, content);
        let plan = read(&bench, json!([{ "type": "path", "path": path }])).await;
        let choice = json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]);
        let done = apply(&bench, choice).await;
        let collection = done["items"][0]["id"].as_str().unwrap().to_owned();
        let mut item = bench.node(&collection).await["children"][0].clone();
        while bench.node(item.as_str().unwrap()).await["kind"] != "request" {
            item = bench.node(item.as_str().unwrap()).await["children"][0].clone();
        }
        let doc = bench.call("item.read", json!({ "id": item })).await["doc"].clone();
        assert!(!doc.to_string().contains(token), "{name}: {doc}");
        bench
            .send(json!({ "item": item, "doc": doc, "environment": mine }))
            .await;
        let sent = server.requests().pop().unwrap();
        let expected = match name {
            "a.wadl" | "a.wsdl" => format!("Basic {}", STANDARD.encode(format!("an:{token}"))),
            _ => format!("Bearer {token}"),
        };
        assert_eq!(sent.header("authorization"), Some(&*expected), "{name}");
    }
}

/// Teams often keep several collections side by side, each with a `local` environment.
#[tokio::test(flavor = "multi_thread")]
async fn environments_of_the_same_name_say_which_collection_they_belong_to() {
    let bench = Bench::new().await;
    for (name, port) in [("Bán", 1), ("Kho", 2)] {
        put(
            &bench,
            &format!("dự-án/{name}/{name}.http"),
            "GET {{base}}/a\n",
        );
        let environments = json!({ "local": { "base": format!("http://a.test:{port}") } });
        let file = format!("dự-án/{name}/http-client.env.json");
        put(&bench, &file, environments.to_string());
    }
    put(
        &bench,
        "dự-án/chung/http-client.env.json",
        json!({ "local": { "base": "c" }, "riêng": { "base": "r" } }).to_string(),
    );
    let folder = json!([{ "type": "path", "path": place(&bench, "dự-án") }]);
    let environments = |plan: &Value| -> Vec<Value> {
        let files = plan["files"].as_array().unwrap().iter();
        files
            .flat_map(|file| file["environments"].as_array().unwrap().clone())
            .collect()
    };
    let plan = read(&bench, folder.clone()).await;
    let expected = ["local (Bán)", "local (Kho)", "local (chung)", "riêng"];
    let mut shown: Vec<Value> = environments(&plan)
        .iter()
        .map(|one| one["name"].clone())
        .collect();
    shown.sort_by_key(Value::to_string);
    assert_eq!(json!(shown), json!(expected));

    let choices: Vec<Value> = plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| {
            let found = file["environments"].as_array().unwrap().len();
            json!({ "file": file["id"], "environments": vec!["add"; found] })
        })
        .collect();
    apply(&bench, json!(choices)).await;
    let mut kept = names(&bench, "environments").await;
    kept.sort();
    assert_eq!(kept, expected);

    // On reimport the app recognises each side's copy.
    let again = read(&bench, folder).await;
    for environment in environments(&again) {
        assert_eq!(environment["clash"]["name"], environment["name"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn globals_are_added_or_overwritten_as_chosen() {
    let bench = Bench::new().await;
    let file = |value: &str| {
        json!({
            "name": "Globals", "_postman_variable_scope": "globals",
            "values": [
                { "key": "chung", "value": value, "enabled": true },
                { "key": "khoa", "value": format!("kin-{value}"), "type": "secret", "enabled": true },
            ],
        })
    };
    let value = async |name: &str| {
        let list = bench.call("variables.visible", json!({})).await;
        let row = list
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .cloned();
        row.map(|row| row["value"].clone()).unwrap_or_default()
    };
    let plan = read_text(&bench, file("1").to_string()).await;
    assert_eq!(
        plan["files"][0]["globals"][0],
        json!({ "name": "chung", "exists": false })
    );
    let done = apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "globals": "missing" }]),
    )
    .await;
    assert_eq!(done["globals"], 2);
    let set = json!({ "scope": "globals", "name": "chung", "value": "riêng", "secret": false });
    bench.call("variables.set", set).await;

    let plan = read_text(&bench, file("2").to_string()).await;
    let done = apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "globals": "missing" }]),
    )
    .await;
    assert_eq!(done["globals"], 0);
    assert_eq!(value("chung").await, "riêng");

    let plan = read_text(&bench, file("2").to_string()).await;
    apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "globals": "overwrite" }]),
    )
    .await;
    assert_eq!(value("chung").await, "2");
    assert_eq!(reveal(&bench, "globals", "khoa").await, "kin-2");
    assert!(!bench.files().contains("kin-"));
    undo(&bench).await;
    assert_eq!(value("chung").await, "riêng");
    assert_eq!(reveal(&bench, "globals", "khoa").await, "kin-1");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_can_go_inside_another_one() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection", "name": "Tổng", "auth": { "type": "bearer", "token": "{{khoa}}" },
        "variables": [{ "name": "base", "value": "http://goc.test" }],
    });
    let root = bench.add(None, doc).await;
    let plan = read_text(&bench, shop("Cửa hàng", "http://a.test").to_string()).await;
    let choice = json!([{ "file": plan["files"][0]["id"], "collections": ["add"], "place": root }]);
    let done = apply(&bench, choice).await;
    let id = done["items"][0]["id"].as_str().unwrap();
    let folder = bench.call("item.read", json!({ "id": id })).await;
    assert_eq!(folder["kind"], "folder");
    assert_eq!(
        folder["doc"]["auth"]["type"], "none",
        "must not inherit the auth of what contains it"
    );
    let doc = bench.call("item.read", json!({ "id": root })).await["doc"].clone();
    assert_eq!(doc["variables"][0]["value"], "http://goc.test");
    assert_eq!(doc["variables"][1]["name"], "base 2");
    assert_eq!(doc["variables"][1]["value"], "http://a.test");
    assert_eq!(doc["variables"][2]["name"], "khoa");
    assert_eq!(reveal(&bench, &root, "khoa").await, "bi-mat-cua-toi");
    let notes = done["notes"].as_array().unwrap();
    assert!(notes.iter().any(|note| note["place"] == "base"
        && note["item"] == json!(root)
        && note["text"].as_str().unwrap().contains("base 2")));
    undo(&bench).await;
    let doc = bench.call("item.read", json!({ "id": root })).await["doc"].clone();
    assert_eq!(doc["variables"].as_array().unwrap().len(), 1);
    assert_eq!(reveal(&bench, &root, "khoa").await, Value::Null);
}

/// The address this request would call if it were sent now.
async fn goes_to(bench: &Bench, id: &str, environment: Option<&str>) -> String {
    let doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    let parent = bench.node(id).await["parent"].clone();
    let view = bench
        .call(
            "request.preview",
            json!({ "doc": doc, "parent": parent, "environment": environment }),
        )
        .await;
    view["url"].as_str().unwrap().to_owned()
}

fn api(name: &str, variables: Value, url: &str, script: &str) -> String {
    json!({
        "info": {
            "name": name,
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
        },
        "variable": variables,
        "item": [{
            "name": "Ping",
            "event": [{ "listen": "test", "script": { "exec": [script] } }],
            "request": {
                "method": "GET",
                "url": url,
                "header": [{ "key": "Authorization", "value": "Bearer {{token}}" }],
            },
        }],
    })
    .to_string()
}

async fn child_of(bench: &Bench, folder: &str) -> String {
    let node = bench.node(folder).await;
    node["children"][0].as_str().unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_variable_of_another_value_gets_its_own_name_inside_another_collection() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection", "name": "Old",
        "variables": [
            { "name": "host", "value": "http://old.test" },
            { "name": "version", "value": "v1" },
            { "name": "token", "secret": true },
        ],
    });
    let root = bench.add(None, doc).await;
    bench
        .call(
            "variables.set",
            json!({ "scope": root, "name": "token", "value": "old-token", "secret": true }),
        )
        .await;
    let file = api(
        "New",
        json!([
            { "key": "host", "value": "http://new.test" },
            { "key": "version", "value": "v1" },
            { "key": "base", "value": "{{host}}/api" },
            { "key": "token", "value": "new-token", "type": "secret" },
        ]),
        "{{base}}/{{version}}/ping",
        "pm.collectionVariables.set('host', pm.environment.get('host'))",
    );
    let plan = read_text(&bench, file).await;
    let choice = json!([{ "file": plan["files"][0]["id"], "collections": ["add"], "place": root }]);
    let done = apply(&bench, choice).await;
    // The note opens the variable under its new name, in the collection that now holds it.
    assert_eq!(done["notes"][0]["place"], "host");
    assert_eq!(done["notes"][0]["item"], root);
    assert_eq!(done["notes"][0]["variable"], "host 2");

    let folder = done["items"][0]["id"].as_str().unwrap();
    let request = child_of(&bench, folder).await;
    assert_eq!(
        goes_to(&bench, &request, None).await,
        "http://new.test/api/v1/ping"
    );
    let doc = bench.call("item.read", json!({ "id": request })).await["doc"].clone();
    assert_eq!(doc["headers"][0]["value"], "Bearer {{token 2}}");
    assert_eq!(
        doc["scripts"]["afterResponse"],
        "pm.collectionVariables.set('host 2', pm.environment.get('host 2'))"
    );
    assert_eq!(reveal(&bench, &root, "token").await, "old-token");
    assert_eq!(reveal(&bench, &root, "token 2").await, "new-token");
    let doc = bench.call("item.read", json!({ "id": root })).await["doc"].clone();
    let names: Vec<&str> = doc["variables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    // `base` clashes with nothing and keeps its name, while its value points at the new name of `host`.
    assert_eq!(
        names,
        ["host", "version", "token", "host 2", "base", "token 2"]
    );
    assert_eq!(doc["variables"][4]["value"], "{{host 2}}/api");
}

#[tokio::test(flavor = "multi_thread")]
async fn importing_the_same_collection_twice_inside_shares_the_renamed_variable() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection", "name": "Old",
        "variables": [{ "name": "host", "value": "http://old.test" }],
    });
    let root = bench.add(None, doc).await;
    let file = api(
        "New",
        json!([{ "key": "host", "value": "http://new.test" }]),
        "{{host}}/ping",
        "",
    );
    for _ in 0..2 {
        let plan = read_text(&bench, file.clone()).await;
        let choice =
            json!([{ "file": plan["files"][0]["id"], "collections": ["add"], "place": root }]);
        let done = apply(&bench, choice).await;
        let folder = done["items"][0]["id"].as_str().unwrap();
        let request = child_of(&bench, folder).await;
        assert_eq!(
            goes_to(&bench, &request, None).await,
            "http://new.test/ping"
        );
    }
    let doc = bench.call("item.read", json!({ "id": root })).await["doc"].clone();
    assert_eq!(doc["variables"].as_array().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_environment_imported_with_a_renamed_variable_still_overrides_it() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection", "name": "Old",
        "variables": [{ "name": "host", "value": "http://old.test" }],
    });
    let root = bench.add(None, doc).await;
    let collection = api(
        "New",
        json!([{ "key": "host", "value": "http://new.test" }]),
        "{{host}}/ping",
        "",
    );
    let environment = json!({
        "name": "Staging",
        "values": [{ "key": "host", "value": "http://staging.test", "enabled": true }],
        "_postman_variable_scope": "environment",
    });
    let plan = read(
        &bench,
        json!([
            { "type": "text", "text": collection },
            { "type": "text", "text": environment.to_string() },
        ]),
    )
    .await;
    let choice = json!([
        { "file": plan["files"][0]["id"], "collections": ["add"], "place": root },
        { "file": plan["files"][1]["id"], "environments": ["add"], "place": root },
    ]);
    let done = apply(&bench, choice).await;
    let item = |kind: &str| {
        let mut items = done["items"].as_array().unwrap().iter();
        let found = items.find(|one| one["kind"] == kind).unwrap();
        found["id"].as_str().unwrap().to_owned()
    };
    let request = child_of(&bench, &item("folder")).await;
    let staging = item("environment");
    assert_eq!(
        goes_to(&bench, &request, Some(&staging)).await,
        "http://staging.test/ping"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_variable_says_when_an_environment_no_longer_reaches_it() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection", "name": "Old",
        "variables": [
            { "name": "host", "value": "http://old.test" },
            { "name": "version", "value": "v1" },
        ],
    });
    let root = bench.add(None, doc).await;
    let staging = json!({
        "kind": "environment", "name": "Staging",
        "variables": [{ "name": "host", "value": "http://staging.test" }],
    });
    bench.add(None, staging).await;
    let file = api(
        "New",
        json!([
            { "key": "host", "value": "http://new.test" },
            { "key": "version", "value": "v2" },
        ]),
        "{{host}}/{{version}}",
        "",
    );
    let plan = read_text(&bench, file).await;
    let choice = json!([{ "file": plan["files"][0]["id"], "collections": ["add"], "place": root }]);
    let done = apply(&bench, choice).await;
    let said = |place: &str| {
        let notes = done["notes"].as_array().unwrap();
        let note = notes.iter().find(|note| note["place"] == place).unwrap();
        note["text"].as_str().unwrap().to_owned()
    };
    let host = said("host");
    assert!(
        host.contains("environments that set host don't reach it"),
        "{host}"
    );
    let version = said("version");
    assert!(!version.contains("environments"), "{version}");
}

#[tokio::test(flavor = "multi_thread")]
async fn loose_requests_need_a_place() {
    let bench = Bench::new().await;
    let text = "kind: request\nid: r1\nname: Lẻ loi\nmethod: GET\nurl: http://a.test/x\n";
    let put =
        |name: &str| json!({ "type": "file", "name": name, "content": STANDARD.encode(text) });
    let sources = json!([put("một.yaml"), put("hai.yaml")]);
    let plan = read(&bench, sources.clone()).await;
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{plan}");
    assert_eq!(files[0]["requests"][0]["name"], "Lẻ loi");
    let choose = |extra: Value| -> Value {
        let row = |file: &Value| {
            let mut row = json!({ "file": file["id"], "requests": true });
            row.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            row
        };
        files.iter().map(row).collect()
    };
    bench
        .fails(
            "import.apply",
            json!({ "id": "lần", "choices": choose(json!({})) }),
        )
        .await;
    let done = apply(&bench, choose(json!({ "group": "Đã nhập" }))).await;
    assert_eq!(done["items"].as_array().unwrap().len(), 1);
    let id = done["items"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        bench.node(&id).await["children"].as_array().unwrap().len(),
        2
    );
    read(&bench, sources).await;
    apply(&bench, choose(json!({ "place": id }))).await;
    assert_eq!(
        bench.node(&id).await["children"].as_array().unwrap().len(),
        4
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_file_does_not_stop_the_others() {
    let bench = Bench::new().await;
    let good = put(&bench, "tốt.json", shop("Tốt", "http://a.test").to_string());
    let broken = put(&bench, "hỏng.json", "{\n  \"info\": {},,\n}");
    let gone = place(&bench, "không có.json");
    let empty = put(&bench, "trống.json", "");
    let sources: Value = [&good, &broken, &gone, &empty]
        .iter()
        .map(|path| json!({ "type": "path", "path": path }))
        .collect();
    let plan = read(&bench, sources).await;
    let file = |name: &str| {
        let files = plan["files"].as_array().unwrap();
        files
            .iter()
            .find(|file| file["name"] == name)
            .unwrap_or_else(|| panic!("{name}: {plan}"))
    };
    assert_eq!(file("hỏng.json")["error"]["line"], 2);
    assert!(file("hỏng.json")["error"]["column"].as_u64().unwrap() > 1);
    assert!(
        file("không có.json")["error"]["message"]
            .as_str()
            .unwrap()
            .contains("the file is gone")
    );
    assert!(
        file("trống.json")["error"]["message"]
            .as_str()
            .unwrap()
            .contains("nothing in it")
    );
    apply(
        &bench,
        json!([{ "file": file("tốt.json")["id"], "collections": ["add"] }]),
    )
    .await;
    assert_eq!(names(&bench, "collections").await, ["Tốt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_is_searched_and_unknown_files_are_only_counted() {
    let bench = Bench::new().await;
    put(&bench, "kho/a.json", shop("A", "http://a.test").to_string());
    put(&bench, "kho/sâu/.env", "HOST=http://a.test");
    put(
        &bench,
        "kho/node_modules/b.json",
        shop("B", "http://a.test").to_string(),
    );
    put(&bench, "kho/README.md", "# đọc tôi");
    put(&bench, "kho/ảnh.png", [0x89, b'P', 0, 0]);
    let path = place(&bench, "kho");
    let plan = read(&bench, json!([{ "type": "path", "path": path }])).await;
    let files: Vec<_> = plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["name"].clone())
        .collect();
    assert_eq!(files, ["kho/a.json", "kho/sâu/.env"]);
    assert_eq!(plan["ignoredCount"], 2);
    assert_eq!(plan["files"][1]["environments"][0]["name"], "sâu");
}

fn zipped(files: &[(&str, String)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, content) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_data_dump_is_read_straight_from_its_zip() {
    let bench = Bench::new().await;
    let environment = json!({
        "id": "e1", "name": "Thật", "_postman_variable_scope": "environment",
        "values": [{ "key": "khoa", "value": "kin-lam", "type": "secret", "enabled": true }],
    });
    let bytes = zipped(&[
        (
            "archive.json",
            json!({ "collection": { SHOP: true }, "environment": { "e1": true } }).to_string(),
        ),
        (
            &format!("collection/{SHOP}.json"),
            shop("Cửa hàng", "http://a.test").to_string(),
        ),
        ("environment/e1.json", environment.to_string()),
    ]);
    let sources =
        json!([{ "type": "file", "name": "dump.zip", "content": STANDARD.encode(bytes) }]);
    let plan = read(&bench, sources).await;
    assert_eq!(plan["ignoredCount"], 0);
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    let choices: Value = files
        .iter()
        .map(|file| json!({ "file": file["id"], "collections": ["add"], "environments": ["add"] }))
        .collect();
    let done = apply(&bench, choices).await;
    assert_eq!(done["items"].as_array().unwrap().len(), 2);
    assert_eq!(names(&bench, "environments").await, ["Thật"]);
    assert_eq!(reveal(&bench, "e1", "khoa").await, "kin-lam");
    assert!(!bench.files().contains("kin-lam"));
}

/// A single file like Postman's data export while signed out, with collections in the old format.
#[tokio::test(flavor = "multi_thread")]
async fn a_data_export_of_postman_brings_everything_in() {
    let bench = Bench::new().await;
    let dump = json!({
        "version": 1,
        "collections": [{
            "id": "c1", "name": "Nháp của tôi", "order": ["r1"], "folders": [], "folders_order": [],
            "requests": [{
                "id": "r1", "name": "Xem đơn", "method": "POST", "url": "{{goc}}/don",
                "headers": "X-App: s1\n", "dataMode": "raw", "rawModeData": "{\"so\":1}",
            }],
        }],
        "environments": [{
            "id": "e1", "name": "Máy mình",
            "values": [{ "key": "goc", "value": "http://a.test", "enabled": true }],
        }],
        "globals": [{ "key": "chung", "value": "1", "enabled": true }],
        "headerPresets": [
            { "id": "h1", "name": "Bộ header", "headers": [{ "key": "X-Kênh", "value": "web" }] },
        ],
    });
    let plan = read_text(&bench, dump.to_string()).await;
    let file = &plan["files"][0];
    assert_eq!(file["format"], "postman-dump");
    assert_eq!(file["counts"]["headerPresets"], 1);
    let choices = json!([{
        "file": file["id"], "collections": ["add"], "environments": ["add"], "globals": "missing",
    }]);
    apply(&bench, choices).await;

    assert_eq!(names(&bench, "collections").await, ["Nháp của tôi"]);
    assert_eq!(names(&bench, "environments").await, ["Máy mình"]);
    let tree = bench.call("workspace.tree", json!({})).await;
    let collection = tree["collections"][0].as_str().unwrap();
    let request = &tree["nodes"][collection]["children"][0];
    let doc = bench.call("item.read", json!({ "id": request })).await["doc"].clone();
    assert_eq!(
        (&doc["name"], &doc["method"]),
        (&json!("Xem đơn"), &json!("POST"))
    );
    assert_eq!(doc["url"], "{{goc}}/don");
    assert_eq!(doc["headers"][0]["name"], "X-App");
    assert_eq!(doc["body"]["text"], "{\"so\":1}");
    let globals = bench.call("item.read", json!({ "id": "globals" })).await;
    assert_eq!(globals["doc"]["variables"][0]["name"], "chung");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_is_downloaded_with_the_settings_of_the_app() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply("/shop.json", Reply::json(&shop("Từ mạng", "http://a.test")));
    server.reply("/missing", Reply::new(404));
    let plan = read_text(&bench, server.url("/shop.json?token=rat-kin")).await;
    assert_eq!(plan["files"][0]["name"], "shop.json");
    assert_eq!(plan["files"][0]["collections"][0]["name"], "Từ mạng");
    let plan = read_text(&bench, server.url("/missing?token=rat-kin")).await;
    assert!(
        plan["files"][0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("404")
    );
    let plan = read_text(&bench, "http://127.0.0.1:1/x.json?token=rat-kin").await;
    assert!(plan["files"][0]["error"].is_object());
    assert!(!plan.to_string().contains("rat-kin"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_is_cloned_without_running_its_hooks() {
    let bench = Bench::new().await;
    let repo = place(&bench, "repo");
    put(
        &bench,
        "repo/api/shop.json",
        shop("Trong repo", "http://a.test").to_string(),
    );
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["add", "api/shop.json"]);
    git(&["commit", "-q", "-m", "x"]);
    let plan = read_text(&bench, format!("file://{}", repo.display())).await;
    assert_eq!(
        plan["files"][0]["collections"][0]["name"], "Trong repo",
        "{plan}"
    );
    assert_eq!(
        plan["files"][0]["path"],
        Value::Null,
        "the temporary copy will be gone, so it is not followed"
    );
    let plan = read_text(&bench, format!("file://{}/khong-co", repo.display())).await;
    assert!(
        plan["files"][0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("there is no repository")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_stops_a_reading_that_is_still_waiting() {
    let bench = Bench::new().await;
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/x.json", silent.local_addr().unwrap());
    let (app, workspace) = (bench.app.clone(), bench.workspace.clone());
    let reading = tokio::spawn(async move {
        let params = json!({ "id": "lần", "sources": [{ "type": "text", "text": url }] });
        app.call(Some(&workspace), "import.read", params).await
    });
    let (_socket, _) = silent.accept().await.unwrap();
    // The workspace stays usable while downloading.
    bench
        .add(None, json!({ "kind": "collection", "name": "Vẫn chạy" }))
        .await;
    bench.call("import.close", json!({ "id": "lần" })).await;
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), reading)
        .await
        .unwrap();
    assert_eq!(result.unwrap().unwrap_err().code, ErrorCode::Refused);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_import_cannot_be_undone_under_a_newer_one() {
    let bench = Bench::new().await;
    for (id, take) in [("trước", "add"), ("sau", "replace")] {
        let text = shop("Cửa hàng", take).to_string();
        let sources = json!([{ "type": "text", "text": text }]);
        let plan = bench
            .call("import.read", json!({ "id": id, "sources": sources }))
            .await;
        let choices = json!([{ "file": plan["files"][0]["id"], "collections": [take] }]);
        bench
            .call("import.apply", json!({ "id": id, "choices": choices }))
            .await;
    }
    let error = bench.fails("import.undo", json!({ "id": "trước" })).await;
    assert!(error.message.contains("later import"), "{}", error.message);
    assert!(bench.files().contains("replace"));
    for id in ["sau", "trước"] {
        bench.call("import.undo", json!({ "id": id })).await;
    }
    assert!(names(&bench, "collections").await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_refuses_when_the_old_copy_is_gone_for_good() {
    let bench = Bench::new().await;
    for take in ["add", "replace"] {
        let plan = read_text(&bench, shop("Cửa hàng", take).to_string()).await;
        apply(
            &bench,
            json!([{ "file": plan["files"][0]["id"], "collections": [take] }]),
        )
        .await;
    }
    let list = bench.call("trash.list", json!({})).await;
    let ids: Vec<&Value> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["id"])
        .collect();
    bench.call("trash.purge", json!({ "ids": ids })).await;
    let error = bench.fails("import.undo", json!({ "id": "lần" })).await;
    assert!(error.message.contains("trash"));
    assert_eq!(names(&bench, "collections").await, ["Cửa hàng"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_works_after_the_user_already_deleted_what_was_imported() {
    let bench = Bench::new().await;
    let shop_id = bench
        .add(None, json!({ "kind": "collection", "name": "Có sẵn" }))
        .await;
    bench
        .add(Some(&shop_id), request("Xem", "http://a.test"))
        .await;
    let plan = read_text(&bench, shop("Cửa hàng", "http://a.test").to_string()).await;
    apply(
        &bench,
        json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]),
    )
    .await;
    bench.call("item.remove", json!({ "ids": [SHOP] })).await;
    undo(&bench).await;
    assert_eq!(names(&bench, "collections").await, ["Có sẵn"]);
}

fn dropped(name: &str, content: impl AsRef<[u8]>) -> Value {
    json!({ "type": "file", "name": name, "content": STANDARD.encode(content) })
}

fn file_names(plan: &Value) -> Vec<&str> {
    let files = plan["files"].as_array().unwrap().iter();
    files.map(|file| file["name"].as_str().unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn pressing_import_twice_brings_in_one_copy() {
    let bench = Bench::new().await;
    let plan = read_text(&bench, shop("Cửa hàng", "http://a.test").to_string()).await;
    let choices = json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]);
    let params = json!({ "id": "lần", "choices": choices });
    let press = || {
        bench
            .app
            .call(Some(&bench.workspace), "import.apply", params.clone())
    };
    let (one, two) = tokio::join!(press(), press());
    assert!(one.is_ok() != two.is_ok());
    assert_eq!(names(&bench, "collections").await, ["Cửa hàng"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_import_can_be_corrected_and_sent_again() {
    let bench = Bench::new().await;
    let plan = read_text(&bench, "A=1").await;
    let choices = |name: &str| {
        json!([{ "file": plan["files"][0]["id"], "dotenv": {
            "name": name, "variables": [], "watch": false,
        } }])
    };
    bench
        .fails(
            "import.apply",
            json!({ "id": "lần", "choices": choices("") }),
        )
        .await;
    apply(&bench, choices("Thử")).await;
    assert_eq!(names(&bench, "environments").await, ["Thử"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn files_keep_their_id_and_options_when_more_are_added() {
    let bench = Bench::new().await;
    let path = put(&bench, "a.json", shop("A", "http://a.test").to_string());
    let mut sources = vec![
        json!({ "type": "path", "path": path }),
        dropped("b.json", shop("B", "http://b.test").to_string()),
    ];
    let plan = read(&bench, json!(sources)).await;
    let ids = |plan: &Value| -> Vec<Value> {
        let files = plan["files"].as_array().unwrap().iter();
        files.map(|file| file["id"].clone()).collect()
    };
    let before = ids(&plan);
    let choose = |file: &Value, value: &str| {
        let params = json!({ "id": "lần", "file": file, "options": { "kiểu": value } });
        bench
            .app
            .call(Some(&bench.workspace), "import.options", params)
    };
    let (one, two) = tokio::join!(choose(&before[0], "một"), choose(&before[1], "hai"));
    assert!(one.is_ok() && two.is_ok());

    sources.push(json!({ "type": "text", "text": "A=1" }));
    sources.push(dropped("0.json", shop("C", "http://c.test").to_string()));
    let plan = read(&bench, json!(sources)).await;
    let after = ids(&plan);
    assert_eq!(after.len(), 4);
    for (id, kind) in before.iter().zip(["một", "hai"]) {
        let at = after.iter().position(|one| one == id).unwrap();
        assert_eq!(plan["files"][at]["chosen"]["kiểu"], kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn dropped_files_are_never_lost_or_mixed_up() {
    let bench = Bench::new().await;
    let one = shop("Một", "http://a.test").to_string();
    let sources = json!([
        dropped("kho/đơn.json", &one),
        dropped("đơn.json", &one),
        dropped("đơn.json", shop("Hai", "http://a.test").to_string()),
        dropped("đơn.json", &one),
        dropped("hỏng.json", "{"),
        dropped(".ẩn.json", &one),
        dropped("kho/đọc tôi.md", "# x"),
    ]);
    let plan = read(&bench, sources).await;
    let mut names = file_names(&plan);
    names.sort_unstable();
    assert_eq!(
        names,
        [
            ".ẩn.json",
            "hỏng.json",
            "kho/đơn.json",
            "đơn (2).json",
            "đơn.json"
        ]
    );
    assert_eq!(plan["ignored"], json!(["kho/đọc tôi.md"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_address_copied_from_a_browser_is_a_path() {
    let bench = Bench::new().await;
    let path = put(
        &bench,
        "đơn hàng.json",
        shop("Đơn", "http://a.test").to_string(),
    );
    let url = url::Url::from_file_path(&path).unwrap();
    let plan = read_text(&bench, url.to_string()).await;
    assert_eq!(file_names(&plan), ["đơn hàng.json"]);

    let gone = place(&bench, "không có");
    let plan = read_text(&bench, gone.to_str().unwrap()).await;
    let message = plan["files"][0]["error"]["message"].as_str().unwrap();
    assert!(message.contains("at this path"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_without_a_name_takes_the_one_of_its_file() {
    let bench = Bench::new().await;
    let mut unnamed = shop("", "http://a.test");
    unnamed["info"]["name"] = json!(" ");
    let sources = json!([
        dropped("kho hàng.postman_collection.json", unnamed.to_string()),
        json!({ "type": "text", "text": unnamed.to_string() }),
    ]);
    let plan = read(&bench, sources).await;
    let name = |at: usize| plan["files"][at]["collections"][0]["name"].clone();
    assert_eq!([name(0), name(1)], ["kho hàng", "Untitled"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_token_in_the_file_goes_to_the_vault_and_is_still_sent() {
    let server = Server::start();
    let bench = Bench::new().await;
    let mut shop = shop("Cửa hàng", &server.url(""));
    shop["auth"] = json!({ "type": "oauth2", "oauth2": [
        { "key": "accessToken", "value": "token-song-1" }, { "key": "addTokenTo", "value": "header" },
    ] });
    let plan = read_text(&bench, shop.to_string()).await;
    let choice = json!([{ "file": plan["files"][0]["id"], "collections": ["add"] }]);
    let done = apply(&bench, choice).await;
    let id = done["items"][0]["id"].as_str().unwrap();
    assert!(!bench.files().contains("token-song"));
    assert!(done["notes"].to_string().contains("oauth_token"), "{done}");
    assert_eq!(reveal(&bench, id, "oauth_token").await, "token-song-1");
    let doc = json!({ "name": "Đơn", "method": "GET", "url": "{{base}}/x" });
    bench.send(json!({ "doc": doc, "parent": id })).await;
    let sent = server.requests().pop().unwrap();
    assert_eq!(sent.header("authorization"), Some("Bearer token-song-1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn header_presets_of_a_data_dump_are_added_and_undone() {
    let bench = Bench::new().await;
    let headers = json!([{ "name": "Accept", "value": "application/json" }]);
    let mine = json!({ "preset": { "id": "", "name": "JSON", "headers": headers } });
    bench.call("presets.save", mine).await;
    let dump = json!({
        "version": 1,
        "collections": [],
        "environments": [],
        "headerPresets": [
            { "id": "a", "name": "json", "headers": [{ "key": "Accept", "value": "text/plain" }] },
            { "id": "b", "name": "JSON", "headers": [{ "key": "Accept", "value": "application/json" }] },
            { "id": "c", "name": "Kênh", "headers": [{ "key": "X-Kênh", "value": "web" }] },
        ],
    });
    let plan = read_text(&bench, dump.to_string()).await;
    assert_eq!(plan["files"][0]["counts"]["headerPresets"], 3);
    let file = &plan["files"][0]["id"];
    let choices = json!([{ "file": file, "collections": [], "environments": [] }]);
    let done = apply(&bench, choices).await;
    assert_eq!(done["headerPresets"], 2);
    let names = |list: Value| -> Vec<String> {
        let list = list.as_array().unwrap().clone();
        list.iter()
            .map(|one| one["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let list = bench.call("presets.list", json!({})).await;
    assert_eq!(names(list), ["JSON", "json (2)", "Kênh"]);
    undo(&bench).await;
    let list = bench.call("presets.list", json!({})).await;
    assert_eq!(names(list), ["JSON"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn formats_are_listed_the_way_people_look_for_them() {
    let bench = Bench::new().await;
    let listed = bench.call("import.formats", json!({})).await;
    let ids: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.first(), Some(&"postman"), "{ids:?}");
    let last_of_postman = ids
        .iter()
        .rposition(|id| id.starts_with("postman"))
        .unwrap();
    assert_eq!(
        last_of_postman + 1,
        ids.iter().filter(|id| id.starts_with("postman")).count()
    );
    assert_eq!(
        ids[ids.len() - 5..],
        ["openapi", "swagger", "raml", "wsdl", "wadl"]
    );
}
