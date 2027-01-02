//! Keeping a collection in step with its specification.

use std::{fs, path::PathBuf};

use apivo_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::Bench;

pub(super) const OLD: &str = "openapi: 3.0.3
info: { title: Shop }
servers: [{ url: 'https://shop.test' }]
paths:
  /pets:
    get:
      summary: List pets
      operationId: listPets
      parameters: [{ name: limit, in: query, schema: { type: integer, example: 10 } }]
      responses: { '200': { description: ok } }
    post:
      summary: Add a pet
      operationId: addPet
      requestBody:
        content:
          application/json:
            schema: { type: object, properties: { name: { type: string, example: Tom } } }
      responses: { '201': { description: ok } }
  /pets/{petId}:
    get:
      summary: Read a pet
      operationId: getPet
      parameters: [{ name: petId, in: path, required: true, schema: { type: string } }]
      responses: { '200': { description: ok } }
  /old:
    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }
";

pub(super) fn newer() -> String {
    OLD.replace(
        "example: 10 } }]",
        "example: 10 } }, { name: sort, in: query, schema: { type: string, example: name } }]",
    )
    .replace(
        "example: Tom } } }",
        "example: Tom }, age: { type: integer, example: 3 } } }",
    )
    .replace("{petId}", "{id}")
    .replace("name: petId", "name: id")
    .replace(
        "  /old:\n    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }\n",
        "  /owners:\n    get: { summary: List owners, operationId: listOwners, responses: { '200': { description: ok } } }\n",
    )
}

/// A specification kept outside the workspace.
pub(super) fn spec_file(bench: &Bench, text: &str) -> PathBuf {
    let path = bench.dir().join("api.yaml");
    fs::write(&path, text).unwrap();
    path
}

/// Imports a specification and returns the collection's ID.
pub(super) async fn import(bench: &Bench, source: Value) -> String {
    let params = json!({ "id": "run", "sources": [source] });
    let plan = bench.call("import.read", params).await;
    let choice = json!({ "file": plan["files"][0]["id"], "collections": ["add"] });
    let params = json!({ "id": "run", "choices": [choice] });
    bench.call("import.apply", params).await;
    find(bench, "Shop").await
}

pub(super) async fn find(bench: &Bench, name: &str) -> String {
    let tree = bench.call("workspace.tree", json!({})).await;
    let nodes = tree["nodes"].as_object().unwrap();
    let found = nodes.iter().find(|(_, node)| node["name"] == name);
    found.unwrap_or_else(|| panic!("no item {name}")).0.clone()
}

pub(super) async fn read(bench: &Bench, name: &str) -> Value {
    let id = find(bench, name).await;
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

pub(super) async fn change(bench: &Bench, name: &str, edit: impl FnOnce(&mut Value)) {
    let id = find(bench, name).await;
    let mut doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    edit(&mut doc);
    bench
        .call("item.save", json!({ "id": id, "doc": doc }))
        .await;
}

async fn compare(bench: &Bench, collection: &str) -> Value {
    let params = json!({ "collection": collection });
    bench.call("spec.compare", params).await
}

/// The numbers of the changes of a kind.
fn numbers(comparison: &Value, kind: &str) -> Vec<u64> {
    let changes = comparison["changes"].as_array().unwrap();
    let found = changes.iter().filter(|one| one["kind"] == kind);
    found.map(|one| one["n"].as_u64().unwrap()).collect()
}

fn all(comparison: &Value) -> Vec<u64> {
    [numbers(comparison, "update"), numbers(comparison, "new")].concat()
}

async fn apply(bench: &Bench, comparison: &Value, changes: Vec<u64>, keep: Vec<u64>) -> Value {
    let params = json!({ "comparison": comparison["id"], "changes": changes, "keep": keep });
    bench.call("spec.apply", params).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newer_specification_is_taken_without_losing_what_the_user_wrote() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    change(&bench, "List pets", |doc| {
        doc["scripts"] = json!({ "afterResponse": "pm.test('ok', () => {})" });
        doc["headers"] = json!([{ "name": "X-Mine", "value": "1" }]);
    })
    .await;
    change(&bench, "Add a pet", |doc| {
        let text = doc["body"]["text"]
            .as_str()
            .unwrap()
            .replace("Tom", "Jerry");
        doc["body"]["text"] = text.into();
    })
    .await;
    let read_id = find(&bench, "Read a pet").await;
    let collection = bench.call("item.read", json!({ "id": shop })).await["doc"].clone();
    assert_eq!(collection["spec"]["source"], path.to_str().unwrap());

    fs::write(&path, newer()).unwrap();
    let state = bench
        .call("spec.state", json!({ "collection": shop }))
        .await;
    assert_eq!(state["changed"], true, "{state:#}");
    let found = compare(&bench, &shop).await;
    assert_eq!(numbers(&found, "decision"), Vec::<u64>::new(), "{found:#}");
    assert_eq!(numbers(&found, "new").len(), 1, "{found:#}");
    assert_eq!(numbers(&found, "gone").len(), 1, "{found:#}");

    let before = bench.files();
    let done = apply(&bench, &found, all(&found), vec![]).await;
    assert_eq!(done["updated"], 3, "{done:#}");
    assert_eq!(done["added"], 1, "{done:#}");

    let list = read(&bench, "List pets").await;
    assert_eq!(list["scripts"]["afterResponse"], "pm.test('ok', () => {})");
    assert!(list["headers"].to_string().contains("X-Mine"), "{list:#}");
    assert!(list["params"].to_string().contains("sort"), "{list:#}");
    let add = read(&bench, "Add a pet").await["body"]["text"].to_string();
    assert!(add.contains("Jerry") && add.contains("age"), "{add}");
    let renamed = read(&bench, "Read a pet").await;
    assert!(
        renamed["url"].as_str().unwrap().contains(":id"),
        "{renamed:#}"
    );
    assert_eq!(find(&bench, "Read a pet").await, read_id);
    find(&bench, "Old thing").await;
    find(&bench, "List owners").await;
    let state = bench
        .call("spec.state", json!({ "collection": shop }))
        .await;
    assert_eq!(state["changed"], false, "{state:#}");

    let again = compare(&bench, &shop).await;
    assert!(all(&again).is_empty(), "{again:#}");
    assert!(numbers(&again, "decision").is_empty(), "{again:#}");

    bench.call("spec.undo", json!({ "id": done["undo"] })).await;
    assert_eq!(bench.files(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_keeps_what_was_written_after_the_update() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    fs::write(&path, newer()).unwrap();
    let found = compare(&bench, &shop).await;
    let done = apply(&bench, &found, all(&found), vec![]).await;
    change(&bench, "List pets", |doc| {
        doc["description"] = "written since".into()
    })
    .await;

    bench.call("spec.undo", json!({ "id": done["undo"] })).await;
    let list = read(&bench, "List pets").await;
    assert_eq!(list["description"], "written since");
    assert!(!list["params"].to_string().contains("sort"), "{list:#}");
}

/// A request lands in a folder that cannot be written, after the others could be.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_cannot_be_written_whole_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;

    let owner = "  /owners/{id}:
    get: { summary: One owner, tags: [owners], responses: { '200': { description: ok } } }
";
    let bench = Bench::new().await;
    let path = spec_file(&bench, &format!("{OLD}{owner}"));
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    let folder = find_folder(&bench.root(), "owners");
    let added = owner
        .replace("/owners/{id}", "/owners")
        .replace("One owner", "All owners");
    fs::write(&path, format!("{}{owner}{added}", newer())).unwrap();
    let found = compare(&bench, &shop).await;
    let before = bench.files();

    let open = fs::metadata(&folder).unwrap().permissions();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let params = json!({ "comparison": found["id"], "changes": all(&found) });
    let error = bench.fails("spec.apply", params).await;
    fs::set_permissions(&folder, open).unwrap();

    assert!(
        error.message.contains("nothing was changed"),
        "{}",
        error.message
    );
    assert_eq!(bench.files(), before);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_undo_that_failed_can_be_tried_again() {
    use std::os::unix::fs::PermissionsExt;

    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    let before = bench.files();
    fs::write(&path, newer()).unwrap();
    let found = compare(&bench, &shop).await;
    let done = apply(&bench, &found, all(&found), vec![]).await;

    let folder = find_folder(&bench.root(), "shop");
    let open = fs::metadata(&folder).unwrap().permissions();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    bench
        .fails("spec.undo", json!({ "id": done["undo"] }))
        .await;
    fs::set_permissions(&folder, open).unwrap();
    bench.call("spec.undo", json!({ "id": done["undo"] })).await;
    assert_eq!(bench.files(), before);
}

#[cfg(unix)]
fn find_folder(root: &std::path::Path, name: &str) -> PathBuf {
    let mut waiting = vec![root.to_owned()];
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|one| one == name) {
                    return path;
                }
                waiting.push(path);
            }
        }
    }
    panic!("no folder {name}")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_request_is_still_its_operation_after_reopening() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    let id = find(&bench, "List pets").await;
    let params = json!({ "id": id, "name": "My pets" });
    bench.call("item.rename", params).await;
    let bench = bench.restart().await;
    fs::write(&path, newer()).unwrap();

    let found = compare(&bench, &shop).await;
    let changes = found["changes"].as_array().unwrap();
    let mine = changes.iter().find(|one| one["id"] == id.as_str()).unwrap();
    assert_eq!(mine["kind"], "update", "{found:#}");
    apply(&bench, &found, all(&found), vec![]).await;
    let list = read(&bench, "My pets").await;
    assert!(list["params"].to_string().contains("sort"), "{list:#}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_place_both_sides_changed_is_asked_once() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    change(&bench, "Old thing", |doc| {
        doc["url"] = "{{baseUrl}}/mine".into()
    })
    .await;

    let moved = OLD.replace("  /old:", "  /older:");
    fs::write(&path, &moved).unwrap();
    let found = compare(&bench, &shop).await;
    let asked = numbers(&found, "decision");
    assert_eq!(asked.len(), 1, "{found:#}");
    apply(&bench, &found, vec![], asked).await;
    assert_eq!(read(&bench, "Old thing").await["url"], "{{baseUrl}}/mine");
    let found = compare(&bench, &shop).await;
    assert!(numbers(&found, "decision").is_empty(), "{found:#}");

    fs::write(&path, moved.replace("  /older:", "  /oldest:")).unwrap();
    let found = compare(&bench, &shop).await;
    let asked = numbers(&found, "decision");
    assert_eq!(asked.len(), 1, "{found:#}");
    apply(&bench, &found, asked, vec![]).await;
    let url = read(&bench, "Old thing").await["url"].to_string();
    assert!(url.contains("/oldest"), "{url}");
}

#[tokio::test(flavor = "multi_thread")]
async fn applying_the_same_comparison_twice_adds_nothing_twice() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    fs::write(&path, newer()).unwrap();
    let found = compare(&bench, &shop).await;
    let first = apply(&bench, &found, all(&found), vec![]).await;
    assert_eq!((&first["updated"], &first["added"]), (&json!(3), &json!(1)));

    let again = apply(&bench, &found, all(&found), vec![]).await;
    assert_eq!((&again["updated"], &again["added"]), (&json!(0), &json!(0)));
    let tree = bench.call("workspace.tree", json!({})).await;
    let owners = tree["nodes"].as_object().unwrap().values();
    let owners = owners.filter(|node| node["name"] == "List owners").count();
    assert_eq!(owners, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_applies_at_once_add_each_operation_once_and_undo_in_any_order() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    let before = bench.files();
    fs::write(&path, newer()).unwrap();
    let found = compare(&bench, &shop).await;
    let (one, two) = tokio::join!(
        apply(&bench, &found, all(&found), vec![]),
        apply(&bench, &found, all(&found), vec![])
    );
    let sum = |key: &str| one[key].as_u64().unwrap() + two[key].as_u64().unwrap();
    assert_eq!((sum("updated"), sum("added")), (3, 1), "{one} {two}");
    for done in [one, two] {
        bench.call("spec.undo", json!({ "id": done["undo"] })).await;
    }
    assert_eq!(bench.files(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_specification_cannot_reach_beyond_its_own_folder() {
    let server = Server::start();
    server.reply("/parts.yaml", Reply::text("name: fetched-name"));
    let bench = Bench::new().await;
    fs::write(bench.dir().join("private.yaml"), "name: private-name").unwrap();
    fs::create_dir(bench.root().join("specs")).unwrap();
    let text = OLD.replace(
        "parameters: [{ name: limit, in: query, schema: { type: integer, example: 10 } }]",
        &format!(
            "parameters: [{{ $ref: '{}' }}, {{ $ref: '{}' }}, {{ $ref: '../../private.yaml' }}]",
            server.url("/parts.yaml"),
            bench.dir().join("private.yaml").display()
        ),
    );
    fs::write(bench.root().join("specs/api.yaml"), text).unwrap();
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Shop" }))
        .await;
    let params = json!({ "collection": shop, "source": "specs/api.yaml" });
    let found = bench.call("spec.compare", params).await;
    apply(&bench, &found, all(&found), vec![]).await;
    find(&bench, "List pets").await;
    assert!(!bench.files().contains("private-name"));
    assert!(!bench.files().contains("fetched-name"));
    assert!(server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_is_no_specification_is_said_to_be_none() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Shop" }))
        .await;
    let refusal = async |text: &str| {
        let params = json!({ "collection": shop, "source": spec_file(&bench, text) });
        bench.fails("spec.compare", params).await.message
    };
    let other = "this is not an OpenAPI or Swagger document";
    assert_eq!(refusal(r#"{ "hello": 1 }"#).await, other);
    assert_eq!(refusal("hello").await, other);
    let broken = refusal(r#"{ "openapi": "3.0.3", "#).await;
    assert!(broken.contains("ends too early"), "{broken}");
    assert!(refusal("").await.contains("nothing in it"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_is_told_until_something_is_decided_about_it() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    let state = async || {
        let params = json!({ "collection": shop });
        bench.call("spec.state", params).await
    };
    fs::write(&path, newer()).unwrap();
    let old = state().await;
    let found = compare(&bench, &shop).await;
    apply(&bench, &found, vec![], vec![]).await;
    assert_eq!(state().await, old);
    assert_eq!(old["changed"], true);

    // Only the words of the document changed: nothing to choose, so nothing more to say.
    fs::write(&path, format!("# a comment\n{OLD}")).unwrap();
    assert_eq!(state().await["changed"], true);
    let found = compare(&bench, &shop).await;
    assert_eq!(found["changes"], json!([]));
    apply(&bench, &found, vec![], vec![]).await;
    assert_eq!(state().await["changed"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn importing_a_specification_again_offers_the_collection_it_belongs_to() {
    let server = Server::start();
    server.reply("/api.yaml", Reply::text(OLD));
    let bench = Bench::new().await;
    let source = json!({ "type": "text", "text": server.url("/api.yaml?token=abc123") });
    let shop = import(&bench, source.clone()).await;
    let params = json!({ "id": "again", "sources": [source] });
    let plan = bench.call("import.read", params).await;
    let update = &plan["files"][0]["update"];
    assert_eq!(update["collection"], shop, "{plan:#}");
    assert_eq!(update["linked"], true);
    // With the token, or the download it is for would be refused.
    let params = json!({ "collection": shop, "source": update["source"] });
    let found = bench.call("spec.compare", params).await;
    assert_eq!(found["stripped"], true);
    assert!(
        server
            .requests()
            .last()
            .unwrap()
            .target()
            .contains("abc123")
    );
    assert!(!bench.files().contains("abc123"));

    let pasted = json!({ "type": "text", "text": OLD });
    let params = json!({ "id": "pasted", "sources": [pasted] });
    let plan = bench.call("import.read", params).await;
    assert!(plan["files"][0]["update"].is_null(), "{plan:#}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_edited_after_the_comparison_is_left_alone() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    fs::write(&path, newer()).unwrap();
    let found = compare(&bench, &shop).await;
    change(&bench, "List pets", |doc| {
        doc["description"] = "mine".into()
    })
    .await;

    let done = apply(&bench, &found, all(&found), vec![]).await;
    assert_eq!(done["stale"], json!(["List pets"]), "{done:#}");
    assert_eq!(done["updated"], 2, "{done:#}");
    let list = read(&bench, "List pets").await;
    assert!(!list["params"].to_string().contains("sort"), "{list:#}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_set_by_someone_else_is_asked_about_before_anything_is_sent() {
    let server = Server::start();
    server.reply("/api.yaml", Reply::text(OLD));
    let bench = Bench::new().await;
    let secret = server.url("/api.yaml?token=abc123");
    let params = json!({ "id": "said", "sources": [{ "type": "text", "text": secret }] });
    let plan = bench.call("import.read", params).await;
    assert!(
        plan.to_string()
            .contains("token in the address is not saved"),
        "{plan:#}"
    );
    let shop = import(&bench, json!({ "type": "text", "text": secret })).await;
    assert!(!bench.files().contains("abc123"));
    let collection = read(&bench, "Shop").await;
    assert_eq!(collection["spec"]["source"], server.url("/api.yaml"));

    // As if the address had come with the workspace from another person.
    let other = Server::start();
    other.reply("/api.yaml", Reply::text(newer()));
    change(&bench, "Shop", |doc| {
        doc["spec"]["source"] = other.url("/api.yaml").into();
    })
    .await;
    bench
        .call("spec.state", json!({ "collection": shop }))
        .await;
    let found = compare(&bench, &shop).await;
    assert!(found["consent"].is_string(), "{found:#}");
    assert!(other.requests().is_empty());

    let params = json!({ "collection": shop, "allow": true });
    let found = bench.call("spec.compare", params).await;
    assert_eq!(numbers(&found, "new").len(), 1, "{found:#}");
    let found = compare(&bench, &shop).await;
    assert!(found["consent"].is_null(), "{found:#}");

    other.reply("/api.yaml", Reply::new(404));
    let params = json!({ "collection": shop });
    let error = bench.fails("spec.compare", params).await;
    assert!(error.message.contains("404"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_file_from_someone_else_brings_no_trust_of_its_own() {
    let server = Server::start();
    server.reply("/api.yaml", Reply::text(OLD));
    let address = server.url("/api.yaml");
    let bench = Bench::new().await;
    let text = format!(
        "id: 01jgshared00000000000000000\nkind: collection\nname: Shop\nspec:\n  source: {address}\n"
    );
    let file = bench.dir().join("collection.yaml");
    fs::write(&file, &text).unwrap();
    for source in [
        json!({ "type": "text", "text": text }),
        json!({ "type": "path", "path": file }),
    ] {
        let params = json!({ "id": "look", "sources": [source] });
        let plan = bench.call("import.read", params).await;
        assert!(plan["files"][0]["update"].is_null(), "{plan:#}");
        let shop = import(&bench, source).await;
        let doc = read(&bench, "Shop").await;
        assert_eq!(doc["spec"]["source"], address, "{doc:#}");
        let found = compare(&bench, &shop).await;
        assert!(found["consent"].is_string(), "{found:#}");
        assert!(server.requests().is_empty());
        bench.call("item.remove", json!({ "ids": [shop] })).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_that_leads_elsewhere_is_remembered_as_it_was_given() {
    let server = Server::start();
    let to = |path: &str| Reply::new(302).header("Location", path);
    server.reply("/latest", to("/v1.yaml?signature=abc123"));
    server.reply("/v1.yaml", Reply::text(OLD));
    server.reply("/v2.yaml", Reply::text(newer()));
    let bench = Bench::new().await;
    let source = json!({ "type": "text", "text": server.url("/latest") });
    let shop = import(&bench, source).await;
    let doc = read(&bench, "Shop").await;
    assert_eq!(doc["spec"]["source"], server.url("/latest"));

    server.reply("/latest", to("/v2.yaml"));
    let found = compare(&bench, &shop).await;
    assert_eq!(numbers(&found, "new").len(), 1, "{found:#}");
}

#[tokio::test(flavor = "multi_thread")]
async fn another_computer_named_by_a_collection_is_not_looked_at() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Shop" }))
        .await;
    for source in [
        "//elsewhere.test/share/api.yaml",
        r"\\elsewhere.test\share\api.yaml",
        // The same place, spelled in ways reading a path forgives.
        r#""\\elsewhere.test\share\api.yaml""#,
        "'//elsewhere.test/share/api.yaml'",
        r"\/elsewhere.test\share\api.yaml",
        "~///elsewhere.test/share/api.yaml",
    ] {
        change(&bench, "Shop", |doc| {
            doc["spec"] = json!({ "source": source })
        })
        .await;
        let params = json!({ "collection": shop });
        // Looking would have said that there is no such file.
        let state = bench.call("spec.state", params.clone()).await;
        let problem = state["problem"].as_str().unwrap();
        assert!(problem.contains("outside the workspace"), "{problem}");
        let error = bench.fails("spec.compare", params).await;
        assert!(
            error.message.contains("outside the workspace"),
            "{}",
            error.message
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_from_elsewhere_can_be_linked() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Hand made" }))
        .await;
    let mine = json!({ "kind": "request", "name": "Mine", "method": "GET",
        "url": "https://shop.test/pets", "scripts": { "afterResponse": "// keep" } });
    let id = bench.add(Some(&shop), mine).await;
    let path = spec_file(&bench, OLD);

    let params = json!({ "collection": shop, "source": path });
    bench.call("spec.link", params).await;
    let params = json!({ "collection": shop });
    let state = bench.call("spec.state", params).await;
    assert!(state["applied"].is_null(), "nothing was taken: {state}");
    let found = compare(&bench, &shop).await;
    assert!(numbers(&found, "new").len() == 3, "{found:#}");
    let doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    assert_eq!(doc["scripts"]["afterResponse"], "// keep");
    assert_eq!(doc["url"], "https://shop.test/pets");

    bench
        .call("spec.unlink", json!({ "collection": shop }))
        .await;
    let state = bench
        .call("spec.state", json!({ "collection": shop }))
        .await;
    assert_eq!(state["source"], "");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_record_stays_out_of_exports_and_comparisons_of_files() {
    let bench = Bench::new().await;
    let path = spec_file(&bench, OLD);
    let shop = import(&bench, json!({ "type": "path", "path": path })).await;
    assert!(bench.files().contains("seen:"));
    let out = bench.dir().join("out.json");
    let params = json!({ "format": "postman", "collections": [shop], "path": out });
    let done = bench.call("export.write", params).await;
    assert!(!done.to_string().contains("spec"), "{done:#}");
    assert!(!fs::read_to_string(&out).unwrap().contains("seen"));
}
