use std::collections::BTreeSet;

use apivo_exchange::{Alone, Chosen, Source};
use apivo_store::{CollectionSpec, Doc, Field, RequestDoc, RequestSpec, Tree};
use serde_json::{Map, Value, json};

use super::*;

fn read(document: &str) -> Tree {
    let source = Source {
        name: "shop.yaml",
        bytes: document.as_bytes(),
    };
    let format = crate::formats()
        .iter()
        .find(|one| one.recognizes(&source))
        .unwrap();
    let options = Map::new();
    let chosen = Chosen::new(format.options(), &options);
    let bundle = format.read(&source, &chosen, &Alone).unwrap();
    bundle.collections.into_iter().next().unwrap()
}

/// A shop with one request to read a pet and one to add an order.
fn shop() -> Value {
    json!({
        "openapi": "3.0.3",
        "info": {"title": "Shop", "version": "1"},
        "servers": [{"url": "https://shop.test/v1"}],
        "paths": {
            "/pets/{petId}": {"get": {
                "operationId": "getPet", "summary": "Get pet",
                "parameters": [
                    {"name": "petId", "in": "path", "required": true, "schema": {"type": "string", "example": "p1"}},
                    {"name": "page", "in": "query", "schema": {"type": "integer", "example": 1}}
                ],
                "responses": {"200": {"description": "ok"}}
            }},
            "/orders": {"post": {
                "operationId": "addOrder", "summary": "Add order",
                "requestBody": {"content": {"application/json": {"schema": {"type": "object", "properties": {
                    "item": {"type": "string", "example": "cat"},
                    "count": {"type": "integer", "example": 1}
                }}}}},
                "responses": {"201": {"description": "ok"}}
            }}
        }
    })
}

fn built(document: &Value) -> Tree {
    read(&document.to_string())
}

fn requests(tree: &Tree) -> Vec<(String, RequestDoc)> {
    let mut all = vec![];
    tree.visit(&mut |one| {
        if let Doc::Request(doc) = one.doc.as_ref() {
            all.push((one.id.clone(), doc.as_ref().clone()));
        }
    });
    all
}

fn request(tree: &Tree, method: &str) -> RequestDoc {
    let found = requests(tree)
        .into_iter()
        .find(|one| one.1.method == method);
    found.unwrap().1
}

fn changed(tree: &Tree, method: &str, change: impl Fn(&mut RequestDoc)) -> Tree {
    let mut tree = tree.clone();
    fn walk(tree: &mut Tree, method: &str, change: &impl Fn(&mut RequestDoc)) {
        if let Doc::Request(doc) = std::sync::Arc::make_mut(&mut tree.doc)
            && doc.method == method
        {
            change(doc);
        }
        tree.children
            .iter_mut()
            .for_each(|one| walk(one, method, change));
    }
    walk(&mut tree, method, &change);
    tree
}

fn everything(current: &Tree, fresh: &Tree) -> Comparison {
    let listed = compare(current, fresh, &Choices::default());
    let take = |one: &&Change| matches!(one.kind, ChangeKind::Update | ChangeKind::New);
    let choices = Choices {
        take: listed
            .changes
            .iter()
            .filter(take)
            .map(|one| one.n)
            .collect(),
        ..Choices::default()
    };
    compare(current, fresh, &choices)
}

/// The collection after what a comparison writes, as the app would keep it.
fn written(current: &Tree, done: &Comparison) -> Tree {
    let mut tree = current.clone();
    fn walk(tree: &mut Tree, done: &Comparison) {
        if let Some((_, doc)) = done.updates.iter().find(|one| one.0 == tree.id) {
            tree.doc = std::sync::Arc::new(Doc::Request(Box::new(doc.clone())));
        }
        tree.children.iter_mut().for_each(|one| walk(one, done));
    }
    walk(&mut tree, done);
    tree.children
        .extend(done.adds.iter().map(|one| one.tree.clone()));
    if let Doc::Collection(doc) = std::sync::Arc::make_mut(&mut tree.doc) {
        done.record.put(&mut doc.extra);
    }
    tree
}

fn kinds(done: &Comparison) -> Vec<(ChangeKind, String)> {
    let kind = |one: &Change| (one.kind, one.method.clone());
    done.changes.iter().map(kind).collect()
}

fn property(document: &mut Value, name: &str, schema: Value) {
    let path = "/paths/~1orders/post/requestBody/content/application~1json/schema/properties";
    document.pointer_mut(path).unwrap()[name] = schema;
}

fn with_note() -> Value {
    let mut document = shop();
    property(
        &mut document,
        "note",
        json!({"type": "string", "example": "gift"}),
    );
    document
}

#[test]
fn an_imported_request_remembers_its_operation() {
    let tree = built(&shop());
    let spec = RequestSpec::of(&request(&tree, "GET").extra).unwrap();
    assert_eq!(
        (spec.at.as_str(), spec.operation.as_str()),
        ("GET /pets/{petId}", "getPet")
    );
    let Doc::Collection(doc) = tree.doc.as_ref() else {
        panic!()
    };
    let record = CollectionSpec::of(&doc.extra).unwrap();
    assert_eq!(record.servers, "https://shop.test/v1");
    assert!(!record.hash.is_empty());
}

#[test]
fn the_same_document_differs_in_nothing() {
    let tree = built(&shop());
    let done = compare(&tree, &built(&shop()), &Choices::default());
    assert!(done.changes.is_empty(), "{:?}", done.changes);
    assert!(done.updates.is_empty());
    assert_eq!(done.unchanged, 2);
}

#[test]
fn an_untouched_request_becomes_what_a_new_import_gives() {
    let current = built(&shop());
    let fresh = built(&with_note());
    let done = everything(&current, &fresh);
    assert_eq!(kinds(&done), [(ChangeKind::Update, "POST".to_owned())]);
    assert_eq!(done.updates.len(), 1);
    assert_eq!(done.updates[0].1, request(&fresh, "POST"));
    let again = compare(&written(&current, &done), &fresh, &Choices::default());
    assert!(again.changes.is_empty(), "{:?}", again.changes);
    assert!(again.updates.is_empty());
}

#[test]
fn what_the_user_wrote_survives_and_the_text_keeps_its_layout() {
    let cases = [
        (
            "another value",
            "{\n  \"item\": \"{{item}}\",\n  \"count\": 1\n}",
            "{\n  \"item\": \"{{item}}\",\n  \"count\": 1,\n  \"note\": \"gift\"\n}",
        ),
        (
            "an unquoted variable beside the new key",
            "{\n  \"item\": \"cat\",\n  \"count\": {{count}}\n}",
            "{\n  \"item\": \"cat\",\n  \"count\": {{count}},\n  \"note\": \"gift\"\n}",
        ),
        (
            "one line",
            "{\"item\":\"{{item}}\",\"count\":2}",
            "{\"item\":\"{{item}}\",\"count\":2,\"note\":\"gift\"}",
        ),
        (
            "a number past 2^53",
            "{\n  \"item\": \"cat\",\n  \"count\": 9007199254740993\n}",
            "{\n  \"item\": \"cat\",\n  \"count\": 9007199254740993,\n  \"note\": \"gift\"\n}",
        ),
        (
            "Vietnamese and emoji",
            "{\n  \"item\": \"mèo 🐈\",\n  \"count\": 1\n}",
            "{\n  \"item\": \"mèo 🐈\",\n  \"count\": 1,\n  \"note\": \"gift\"\n}",
        ),
    ];
    for (case, mine, expected) in cases {
        let current = changed(&built(&shop()), "POST", |doc| {
            doc.body.text = mine.to_owned()
        });
        let done = everything(&current, &built(&with_note()));
        assert_eq!(done.updates[0].1.body.text, expected, "{case}");
    }
}

#[test]
fn a_body_that_cannot_be_read_is_asked_about() {
    let current = changed(&built(&shop()), "POST", |doc| {
        doc.body.text = "{\"item\": ".into()
    });
    let done = compare(&current, &built(&with_note()), &Choices::default());
    assert_eq!(kinds(&done), [(ChangeKind::Decision, "POST".to_owned())]);
    assert!(done.updates.is_empty());
}

#[test]
fn scripts_headers_values_and_disabled_rows_are_left_alone() {
    let current = changed(&built(&shop()), "GET", |doc| {
        doc.scripts.after_response = "pm.test('ok', () => {});".into();
        doc.headers.push(Field::new("X-Trace", "abc"));
        doc.path_params[0].value = Some("{{myPet}}".into());
        doc.params[0].value = Some("7".into());
        doc.params[0].enabled = true;
    });
    let mut next = shop();
    next["paths"]["/pets/{petId}"]["get"]["parameters"][1]["schema"]["example"] = json!(2);
    next["paths"]["/pets/{petId}"]["get"]["parameters"]
        .as_array_mut()
        .unwrap()
        .push(
            json!({"name": "lang", "in": "query", "schema": {"type": "string", "example": "vi"}}),
        );
    let done = everything(&current, &built(&next));
    let out = &done.updates[0].1;
    assert_eq!(out.scripts.after_response, "pm.test('ok', () => {});");
    assert!(out.headers.iter().any(|row| row.name == "X-Trace"));
    assert_eq!(out.path_params[0].value.as_deref(), Some("{{myPet}}"));
    assert_eq!(out.params[0].value.as_deref(), Some("7"));
    assert!(out.params[0].enabled);
    assert_eq!(out.params[1].name, "lang");
}

#[test]
fn a_row_the_user_deleted_stays_deleted() {
    let current = changed(&built(&shop()), "GET", |doc| doc.params.clear());
    let mut next = shop();
    next["paths"]["/pets/{petId}"]["get"]["parameters"][1]["schema"]["example"] = json!(2);
    let done = compare(&current, &built(&next), &Choices::default());
    assert!(done.changes.is_empty(), "{:?}", done.changes);
}

#[test]
fn a_part_both_sides_changed_is_asked_once_until_the_document_changes_it_again() {
    let current = changed(&built(&shop()), "GET", |doc| {
        doc.params[0].value = Some("9".into())
    });
    let mut next = shop();
    next["paths"]["/pets/{petId}"]["get"]["parameters"]
        .as_array_mut()
        .unwrap()
        .remove(1);
    let fresh = built(&next);
    let listed = compare(&current, &fresh, &Choices::default());
    assert_eq!(kinds(&listed), [(ChangeKind::Decision, "GET".to_owned())]);
    let part = &listed.changes[0].parts[0];
    assert_eq!(
        (part.mine.as_deref(), part.theirs.as_deref()),
        (Some("9"), None)
    );

    let keep = Choices {
        keep: BTreeSet::from([1]),
        ..Choices::default()
    };
    let done = compare(&current, &fresh, &keep);
    assert_eq!(done.updates[0].1.params[0].value.as_deref(), Some("9"));
    let kept = written(&current, &done);
    assert!(
        compare(&kept, &fresh, &Choices::default())
            .changes
            .is_empty()
    );

    // Given back by the document with a new value: the user's row is theirs to keep, silently.
    let mut third = shop();
    third["paths"]["/pets/{petId}"]["get"]["parameters"][1]["schema"]["example"] = json!(3);
    let done = compare(&kept, &built(&third), &Choices::default());
    assert!(done.changes.is_empty(), "{:?}", done.changes);

    let take = Choices {
        take: BTreeSet::from([1]),
        ..Choices::default()
    };
    let done = compare(&current, &fresh, &take);
    assert!(done.updates[0].1.params.is_empty());
}

#[test]
fn a_new_path_for_the_same_operation_keeps_the_request_and_its_values() {
    let current = changed(&built(&shop()), "GET", |doc| {
        doc.path_params[0].value = Some("{{myPet}}".into());
    });
    let mut next = shop();
    let mut moved = next["paths"]
        .as_object_mut()
        .unwrap()
        .remove("/pets/{petId}")
        .unwrap();
    moved["get"]["parameters"][0]["name"] = json!("id");
    next["paths"]["/animals/{id}"] = moved;
    let done = everything(&current, &built(&next));
    assert_eq!(kinds(&done), [(ChangeKind::Update, "GET".to_owned())]);
    let (id, out) = &done.updates[0];
    assert_eq!(
        *id,
        requests(&current)
            .into_iter()
            .find(|one| one.1.method == "GET")
            .unwrap()
            .0
    );
    assert_eq!(out.url, "{{baseUrl}}/animals/:id");
    assert_eq!(out.path_params.len(), 1);
    assert_eq!(
        (
            out.path_params[0].name.as_str(),
            out.path_params[0].value.as_deref()
        ),
        ("id", Some("{{myPet}}"))
    );
    assert_eq!(RequestSpec::of(&out.extra).unwrap().at, "GET /animals/{id}");
}

#[test]
fn new_and_removed_operations_are_listed_and_nothing_is_deleted() {
    let current = built(&shop());
    let mut next = shop();
    next["paths"].as_object_mut().unwrap().remove("/orders");
    next["paths"]["/users"] =
        json!({"get": {"summary": "List users", "responses": {"200": {"description": "ok"}}}});
    let fresh = built(&next);
    let listed = compare(&current, &fresh, &Choices::default());
    assert_eq!(
        kinds(&listed),
        [
            (ChangeKind::New, "GET".to_owned()),
            (ChangeKind::Gone, "POST".to_owned())
        ]
    );
    let done = everything(&current, &fresh);
    assert_eq!((done.adds.len(), done.updates.len()), (1, 0));
    let out = Choices {
        leave_out: BTreeSet::from([1]),
        ..Choices::default()
    };
    let done = compare(&current, &fresh, &out);
    assert_eq!(done.record.left_out, ["GET /users"]);
    let again = compare(&written(&current, &done), &fresh, &Choices::default());
    assert_eq!(kinds(&again), [(ChangeKind::Gone, "POST".to_owned())]);
}

#[test]
fn a_mark_that_cannot_be_read_asks_instead_of_overwriting() {
    let current = changed(&built(&shop()), "GET", |doc| {
        let mut spec = RequestSpec::of(&doc.extra).unwrap();
        spec.seen = "broken".into();
        spec.put(&mut doc.extra);
        doc.url = "{{baseUrl}}/pets/:petId/full".into();
    });
    let done = compare(&current, &built(&shop()), &Choices::default());
    assert_eq!(kinds(&done), [(ChangeKind::Decision, "GET".to_owned())]);
}

#[test]
fn a_mark_written_by_something_else_is_unknown_and_not_a_crash() {
    let current = changed(&built(&shop()), "GET", |doc| {
        let mut spec = RequestSpec::of(&doc.extra).unwrap();
        spec.seen = json!({"params": {"page": "é1"}, "keys": 5, "headers": "x"}).to_string();
        spec.put(&mut doc.extra);
        doc.params[0].value = Some("9".into());
    });
    let done = compare(&current, &built(&shop()), &Choices::default());
    assert!(done.updates.is_empty());
}

#[test]
fn settling_one_field_of_a_body_leaves_the_others_open() {
    let mine = |text: &str| {
        changed(&built(&shop()), "POST", |doc| {
            doc.body.text = text.to_owned()
        })
    };
    let current = mine("{\"item\": \"dog\", \"count\": 7}");
    let mut next = shop();
    property(&mut next, "item", json!({"type": "integer", "example": 1}));
    property(
        &mut next,
        "count",
        json!({"type": "string", "example": "one"}),
    );
    let fresh = built(&next);
    let listed = compare(&current, &fresh, &Choices::default());
    assert_eq!(listed.changes.len(), 2, "{:?}", listed.changes);
    let first = Choices {
        keep: BTreeSet::from([1]),
        ..Choices::default()
    };
    let current = written(&current, &compare(&current, &fresh, &first));
    let left = compare(&current, &fresh, &Choices::default());
    let names: Vec<&str> = left.changes.iter().map(|one| &*one.parts[0].name).collect();
    assert_eq!(names, ["count"]);
}

#[test]
fn a_body_that_becomes_another_type_is_asked_about_only_when_edited() {
    let mut next = shop();
    let path = "/paths/~1orders/post/requestBody/content/application~1json/schema";
    *next.pointer_mut(path).unwrap() =
        json!({"type": "array", "items": {"type": "string", "example": "cat"}});
    let fresh = built(&next);
    let done = everything(&built(&shop()), &fresh);
    assert_eq!(kinds(&done), [(ChangeKind::Update, "POST".to_owned())]);
    assert_eq!(done.updates[0].1.body, request(&fresh, "POST").body);
    let edited = changed(&built(&shop()), "POST", |doc| {
        doc.body.text = "{\"item\": \"dog\"}".into();
    });
    let asked = compare(&edited, &fresh, &Choices::default());
    assert_eq!(kinds(&asked), [(ChangeKind::Decision, "POST".to_owned())]);
}

#[test]
fn a_collection_from_elsewhere_compares_only_what_a_caller_would_notice() {
    let bare = |tree: &Tree, method: &str| {
        changed(tree, method, |doc| {
            doc.extra.clear();
            doc.name = "my own name".into();
            doc.url = doc.url.replace("{{baseUrl}}", "https://other.test/v2");
        })
    };
    let current = bare(&bare(&built(&shop()), "GET"), "POST");
    let current = changed(&current, "POST", |doc| {
        doc.body.text = "{\"item\": \"dog\", \"count\": {{n}}}".into();
    });
    let done = compare(&current, &built(&shop()), &Choices::default());
    assert!(done.changes.is_empty(), "{:?}", done.changes);
    // Marked now, so the next version of the document is told apart from what the user wrote.
    assert_eq!(done.updates.len(), 2);
    assert!(
        done.updates
            .iter()
            .all(|one| one.1.url.starts_with("https://other.test/v2"))
    );

    let done = compare(&current, &built(&with_note()), &Choices::default());
    assert_eq!(kinds(&done), [(ChangeKind::Decision, "POST".to_owned())]);
}

#[test]
fn a_request_that_may_be_two_operations_is_left_to_the_user() {
    let mut document = shop();
    document["paths"]["/pets/mine"] =
        json!({"get": {"summary": "My pet", "responses": {"200": {"description": "ok"}}}});
    let current = changed(&built(&shop()), "GET", |doc| {
        doc.extra.clear();
        doc.url = "https://x.test/shop/pets/mine".into();
    });
    let current = {
        let mut tree = current;
        fn rename(tree: &mut Tree) {
            if matches!(tree.doc.as_ref(), Doc::Request(doc) if doc.method == "GET") {
                tree.id = "own".into();
            }
            tree.children.iter_mut().for_each(rename);
        }
        rename(&mut tree);
        tree
    };
    let fresh = built(&document);
    let listed = compare(&current, &fresh, &Choices::default());
    let found: Vec<&Change> = listed
        .changes
        .iter()
        .filter(|one| one.kind == ChangeKind::Match)
        .collect();
    assert_eq!(found.len(), 2, "{:?}", kinds(&listed));
    assert!(found.iter().all(|one| one.candidates[0].0 == "own"));
    let chosen = Choices {
        matches: vec![("GET /pets/mine".into(), "own".into())],
        ..Choices::default()
    };
    let listed = compare(&current, &fresh, &chosen);
    let left: Vec<ChangeKind> = listed.changes.iter().map(|one| one.kind).collect();
    assert!(!left.contains(&ChangeKind::Match), "{left:?}");

    // The match is an answer of its own, also while the rest is still open.
    let after = written(&current, &listed);
    let again = compare(&after, &fresh, &Choices::default());
    let found = again.changes.iter().find(|one| one.id == "own").unwrap();
    assert_eq!(found.kind, ChangeKind::Decision);
    let kinds: Vec<ChangeKind> = again.changes.iter().map(|one| one.kind).collect();
    assert!(!kinds.contains(&ChangeKind::Match), "{kinds:?}");
}
