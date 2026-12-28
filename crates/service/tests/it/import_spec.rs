//! Importing API specs: multiple files, web addresses, and what reads back from the workspace
//! afterwards.

use std::{fs, path::PathBuf, process::Command};

use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::Bench;

const MAIN: &str = "openapi: 3.0.3\n\
    info: { title: Kho 📦 }\n\
    servers: [{ url: ../v2 }]\n\
    components: { securitySchemes: { khóa: { type: http, scheme: bearer } } }\n\
    security: [{ khóa: [] }]\n\
    paths:\n\
    \x20 /items: { $ref: paths/items.yaml }\n\
    \x20 /hỏng:\n\
    \x20   get: { summary: Còn dùng được, parameters: [{ $ref: 'mất.yaml#/x' }] }\n";
const ITEMS: &str = "post:\n\
    \x20 tags: [Hàng]\n\
    \x20 summary: Thêm hàng\n\
    \x20 requestBody: { content: { application/json: { schema: { $ref: '../schemas.yaml#/Item' } } } }\n";
const SCHEMAS: &str =
    "Item: { type: object, properties: { tên: { type: string, example: Bút 🖊 } } }\n";

/// A spec split into several files on disk, with one broken place.
fn write_spec(bench: &Bench) -> PathBuf {
    let dir = bench.data_dir().parent().unwrap().join("đặc tả");
    for (name, text) in [
        ("api/openapi.yaml", MAIN),
        ("api/paths/items.yaml", ITEMS),
        ("api/schemas.yaml", SCHEMAS),
        ("đọc.md", "# x"),
    ] {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

async fn read(bench: &Bench, source: Value) -> Value {
    let params = json!({ "id": "lần", "sources": [source] });
    bench.call("import.read", params).await
}

/// Imports the first file and returns the tree.
async fn apply(bench: &Bench, plan: &Value) -> Value {
    let choice = json!({ "file": plan["files"][0]["id"], "collections": ["add"] });
    let params = json!({ "id": "lần", "choices": [choice] });
    bench.call("import.apply", params).await;
    bench.call("workspace.tree", json!({})).await
}

async fn item(bench: &Bench, tree: &Value, name: &str) -> Value {
    let nodes = tree["nodes"].as_object().unwrap();
    let (id, _) = nodes.iter().find(|(_, node)| node["name"] == name).unwrap();
    bench.call("item.read", json!({ "id": id })).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spec_in_many_files_is_imported_from_its_folder() {
    let bench = Bench::new().await;
    let dir = write_spec(&bench);
    let plan = read(&bench, json!({ "type": "path", "path": dir })).await;
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{plan:#}");
    assert_eq!(files[0]["name"], "đặc tả/api/openapi.yaml");
    assert_eq!(plan["ignoredCount"], 1);
    let notes = files[0]["notes"].to_string();
    assert!(
        notes.contains("mất.yaml") && notes.contains("(dòng 9)"),
        "{notes}"
    );

    let tree = apply(&bench, &plan).await;
    let request = item(&bench, &tree, "Thêm hàng").await;
    let text = request.to_string();
    assert!(
        text.contains("Bút 🖊") && text.contains("{{baseUrl}}/items"),
        "{text}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spec_behind_a_link_brings_the_files_it_mentions() {
    let bench = Bench::new().await;
    let server = Server::start();
    let yaml = |text: &str| Reply::new(200).body(text);
    server.reply("/docs/openapi.yaml", yaml(MAIN));
    server.reply("/docs/paths/items.yaml", yaml(ITEMS));
    server.reply("/docs/schemas.yaml", yaml(SCHEMAS));
    let link = server.url("/docs/openapi.yaml?token=rat-kin");
    let plan = read(&bench, json!({ "type": "text", "text": link })).await;
    let file = &plan["files"][0];
    assert_eq!(file["name"], "openapi.yaml", "{plan:#}");
    assert!(!plan.to_string().contains("rat-kin"));

    let seen = server.trail();
    let params = json!({ "id": "lần", "file": file["id"], "options": { "folders": "none" } });
    let changed = bench.call("import.options", params).await;
    assert_eq!(file["counts"]["folders"], 1);
    assert_eq!(changed["counts"]["folders"], 0);
    assert_eq!(
        server.trail(),
        seen,
        "changing the choice does not load again"
    );

    let tree = apply(&bench, &plan).await;
    let request = item(&bench, &tree, "Thêm hàng").await;
    assert!(request.to_string().contains("Bút 🖊"));
    let variables = item(&bench, &tree, "Kho 📦").await["doc"]["variables"].clone();
    assert_eq!(variables[0]["value"], server.url("/v2"));
    assert_eq!(variables[1]["name"], "token");
    assert_eq!(variables[1]["secret"], true);
    assert!(!bench.files().contains("rat-kin"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_that_moves_brings_the_files_beside_where_it_leads() {
    let bench = Bench::new().await;
    let server = Server::start();
    let yaml = |text: &str| Reply::new(200).body(text);
    let moved = Reply::new(302).header("Location", "/bản/v3/openapi.yaml");
    server.reply("/latest", moved);
    server.reply("/b%E1%BA%A3n/v3/openapi.yaml", yaml(MAIN));
    server.reply("/b%E1%BA%A3n/v3/paths/items.yaml", yaml(ITEMS));
    server.reply("/b%E1%BA%A3n/v3/schemas.yaml", yaml(SCHEMAS));
    let link = server.url("/latest");
    let plan = read(&bench, json!({ "type": "text", "text": link })).await;
    assert_eq!(plan["files"][0]["counts"]["requests"], 2, "{plan:#}");
    let tree = apply(&bench, &plan).await;
    let variables = item(&bench, &tree, "Kho 📦").await["doc"]["variables"].clone();
    assert_eq!(variables[0]["value"], server.url("/b%E1%BA%A3n/v2"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_on_its_own_says_how_to_bring_the_others() {
    let bench = Bench::new().await;
    let notes = |plan: Value| plan["files"][0]["notes"].to_string();
    let pasted = read(&bench, json!({ "type": "text", "text": MAIN })).await;
    let pasted = notes(pasted);
    assert!(
        pasted.contains("Drop the whole folder that contains it"),
        "{pasted}"
    );
    let path = write_spec(&bench).join("api/riêng/a.yaml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = "openapi: 3.0.3\npaths: { /a: { $ref: ../paths/items.yaml }, /b: { get: {} } }\n";
    fs::write(&path, text).unwrap();
    let picked = read(&bench, json!({ "type": "path", "path": path })).await;
    let picked = notes(picked);
    assert!(
        picked.contains("Pick the folder that holds both"),
        "{picked}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_only_waits_for_what_the_spec_cannot_know() {
    let bench = Bench::new().await;
    let text = "openapi: 3.0.3\n\
        info: { title: Kho }\n\
        servers: [{ url: 'https://a.test' }]\n\
        components: { securitySchemes: { đn: { type: oauth2, flows: { authorizationCode: {\n\
        \x20 authorizationUrl: 'https://a.test/login', tokenUrl: 'https://a.test/token', scopes: { đọc: '' } } } } } }\n\
        security: [{ đn: [đọc] }]\n\
        paths: { /a: { get: { summary: Xem } } }\n";
    let plan = read(&bench, json!({ "type": "text", "text": text })).await;
    let tree = apply(&bench, &plan).await;
    let kho = item(&bench, &tree, "Kho").await;
    let xem = item(&bench, &tree, "Xem").await;
    let request = json!({ "doc": xem["doc"], "item": xem["id"], "parent": kho["id"] });
    let status = || bench.call("token.status", json!({ "request": request }));
    assert_eq!(status().await["problem"], "missing Client ID");
    let id = json!({ "scope": kho["id"], "name": "clientId", "value": "app-1", "secret": false });
    bench.call("variables.set", id).await;
    let status = status().await;
    assert_eq!(
        (&status["problem"], &status["missing"]),
        (&Value::Null, &json!([]))
    );
    assert_eq!(kho["doc"]["auth"]["accessToken"], Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spec_in_a_repository_is_one_item_too() {
    let bench = Bench::new().await;
    let dir = write_spec(&bench);
    for args in [
        &["init", "-q"][..],
        &["add", "api"],
        &["commit", "-q", "-m", "x"],
    ] {
        let mut git = Command::new("git");
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.test"]);
        assert!(git.args(args).current_dir(&dir).status().unwrap().success());
    }
    let link = url::Url::from_directory_path(&dir).unwrap();
    let plan = read(&bench, json!({ "type": "text", "text": link.as_str() })).await;
    assert_eq!(plan["files"].as_array().unwrap().len(), 1, "{plan:#}");
    assert_eq!(plan["files"][0]["formatName"], "OpenAPI");
    assert_eq!(plan["files"][0]["counts"]["requests"], 2);
}
