//! Round trips with Postman collections and environments.

mod support;

use std::{collections::BTreeMap, sync::Arc};

use s1post_model::{Collection, Item, Listen, Node, parse_scope};
use s1post_store::{
    AuthDoc, BodyKind, CollectionDoc, CompareRules, Doc, ExampleDoc, ExampleResponse, Field,
    FolderDoc, HttpChoice, Place, RequestDoc, SendSettings, Tree, UrlRules, Workspace,
    collection_from_model, collection_to_model, environment_from_scope, scope_from_environment,
    settings_to_model,
};
use serde_json::{Value, json};

fn full_collection() -> Value {
    json!({
        "info": {
            "_postman_id": "c-1",
            "name": "Cửa hàng",
            "description": "Shared **description**",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
            "_exporter_id": "123"
        },
        "item": [
            {
                "id": "f-1",
                "name": "Khách",
                "description": "Customer group",
                "item": [{
                    "id": "r-1",
                    "name": "Tạo khách",
                    "event": [
                        { "listen": "prerequest", "script": { "type": "text/javascript", "exec": ["let a = 1;", "", "a;"] } },
                        { "listen": "test", "script": { "type": "text/javascript", "exec": ["pm.test('ok', () => {});"] } }
                    ],
                    "protocolProfileBehavior": {
                        "strictSSL": false,
                        "disableUrlEncoding": true,
                        "disabledSystemHeaders": { "accept": true },
                        "protocolVersion": "http2",
                        "maxRedirects": 3,
                        "oddKey": { "a": 1 }
                    },
                    "request": {
                        "method": "POST",
                        "header": [
                            { "key": "X-One", "value": "{{a}}", "description": "row one" },
                            { "key": "X-Two", "value": "2", "disabled": true }
                        ],
                        "body": {
                            "mode": "raw",
                            "raw": "{\n  \"a\": {{a}}\n}",
                            "options": { "raw": { "language": "json" } }
                        },
                        "url": {
                            "raw": "{{base}}/customers/:id?page=1&filter#end",
                            "host": ["{{base}}"],
                            "path": ["customers", ":id"],
                            "query": [
                                { "key": "page", "value": "1" },
                                { "key": "filter", "value": null }
                            ],
                            "hash": "end",
                            "variable": [{ "key": "id", "value": "7", "description": "customer ID" }]
                        },
                        "description": "Creates a customer",
                        "proxy": { "host": "10.0.0.1", "port": 8080 }
                    },
                    "response": [{
                        "id": "e-1",
                        "name": "Success",
                        "originalRequest": {
                            "method": "POST",
                            "header": [],
                            "url": {
                                "raw": "{{base}}/customers?x=1",
                                "host": ["{{base}}"],
                                "path": ["customers"],
                                "query": [{ "key": "x", "value": "1" }]
                            }
                        },
                        "status": "Created",
                        "code": 201,
                        "_postman_previewlanguage": "json",
                        "header": [{ "key": "Content-Type", "value": "application/json" }],
                        "body": "{\"id\":7}"
                    }]
                }],
                "auth": { "type": "noauth" }
            },
            {
                "id": "r-2",
                "name": "Upload image",
                "request": {
                    "method": "PUT",
                    "header": [],
                    "auth": {
                        "type": "basic",
                        "basic": [
                            { "key": "username", "value": "lan", "type": "string" },
                            { "key": "password", "value": "{{pass}}", "type": "string" }
                        ]
                    },
                    "body": {
                        "mode": "formdata",
                        "formdata": [
                            { "key": "name", "value": "a", "type": "text", "contentType": "text/csv" },
                            { "key": "image", "type": "file", "src": ["/a.png", "/b.png"], "disabled": true },
                            { "key": "attached", "type": "file", "value": "eGlu", "fileName": "x.txt" }
                        ]
                    },
                    "url": { "raw": "https://a.test/image", "protocol": "https", "host": ["a", "test"], "path": ["image"] }
                }
            },
            {
                "id": "r-3",
                "name": "GraphQL",
                "request": {
                    "method": "POST",
                    "header": [],
                    "body": { "mode": "graphql", "graphql": { "query": "{ me }", "variables": "{\"a\": 1}" } },
                    "url": { "raw": "https://a.test/graphql", "protocol": "https", "host": ["a", "test"], "path": ["graphql"] }
                }
            }
        ],
        "auth": {
            "type": "bearer",
            "bearer": [{ "key": "token", "value": "{{token}}", "type": "string" }]
        },
        "variable": [
            { "key": "base", "value": "https://a.test", "type": "string", "description": "address" },
            { "key": "so", "value": 3, "type": "number" },
            { "key": "off", "value": "x", "disabled": true }
        ],
        "outsideKey": [1, 2]
    })
}

fn read(value: &Value) -> Collection {
    Collection::from_value(value).unwrap()
}

/// The requests in order, with their full names.
fn items(collection: &Collection) -> Vec<&Item> {
    fn walk<'a>(nodes: &'a [Node], found: &mut Vec<&'a Item>) {
        for node in nodes {
            match node {
                Node::Folder(folder) => walk(&folder.nodes, found),
                Node::Item(item) => found.push(item),
            }
        }
    }
    let mut found = vec![];
    walk(&collection.nodes, &mut found);
    found
}

#[test]
fn postman_collection_survives_the_trip() {
    let before = read(&full_collection());
    let after = collection_to_model(&collection_from_model(&before));
    // A variable's "number" type is not kept: the value is still a number, so it is not needed.
    let mut expected = before.clone();
    expected.variables[1].kind = None;
    let wire = |mut collection: Collection| {
        for variable in &mut collection.variables {
            variable.kind = None;
        }
        collection.to_value()
    };
    assert_eq!(wire(after), wire(expected));
}

#[test]
fn documents_show_what_the_user_sees_in_postman() {
    let tree = collection_from_model(&read(&full_collection()));
    let Doc::Collection(shop) = tree.doc.as_ref() else {
        panic!("not a collection");
    };
    assert_eq!(shop.description, "Shared **description**");
    assert_eq!(shop.auth.as_ref().unwrap().kind, "bearer");
    let Doc::Folder(folder) = tree.children[0].doc.as_ref() else {
        panic!("not a folder");
    };
    assert_eq!(folder.auth.as_ref().unwrap().kind, "none");
    let Doc::Request(create) = tree.children[0].children[0].doc.as_ref() else {
        panic!("not a request");
    };
    assert_eq!(create.url, "{{base}}/customers/:id#end");
    assert_eq!(create.description, "Creates a customer");
    assert_eq!(create.params[0], Field::new("page", "1"));
    assert_eq!(create.params[1].value, None);
    assert_eq!(create.path_params[0].value.as_deref(), Some("7"));
    assert_eq!(create.scripts.before_request, "let a = 1;\n\na;");
    assert_eq!(create.body.kind, BodyKind::Json);
    assert_eq!(create.examples[0].response.status, 201);
    assert_eq!(create.examples[0].request.as_ref().unwrap().params.len(), 1);
    let settings = &create.settings;
    assert_eq!(settings.verify_tls, Some(false));
    assert_eq!(settings.encode_url, Some(false));
    assert_eq!(settings.http_version, Some(HttpChoice::Http2));
    assert_eq!(settings.max_redirects, Some(3));
    assert_eq!(settings.hidden_headers, ["accept"]);
    assert_eq!(settings.other["oddKey"], json!({ "a": 1 }));
}

fn collection_with(example: ExampleDoc) -> Tree {
    Tree {
        children: vec![Tree::leaf(Doc::Request(Box::new(RequestDoc {
            examples: vec![example],
            ..RequestDoc::default()
        })))],
        ..Tree::leaf(Doc::Collection(CollectionDoc::default()))
    }
}

fn only_example(tree: &Tree) -> ExampleDoc {
    let Doc::Request(request) = tree.children[0].doc.as_ref() else {
        panic!("not a request");
    };
    request.examples[0].clone()
}

#[test]
fn what_postman_has_no_place_for_survives_the_trip() {
    let example = ExampleDoc {
        id: "e-1".into(),
        name: "Ảnh đại diện 🐸".into(),
        response: ExampleResponse {
            status: 200,
            body: "iVBORw0KGgo=".into(),
            base64: true,
            cut: true,
            ..ExampleResponse::default()
        },
        baseline: true,
        rules: CompareRules {
            ignored: vec!["$.time".into()],
            key: "id".into(),
            ..CompareRules::default()
        },
        ..ExampleDoc::default()
    };
    let mut sent = collection_to_model(&collection_with(example.clone())).to_value();
    let shown = &mut sent["item"][0]["response"][0];
    assert!(shown["body"].as_str().unwrap().contains("binary data"));
    let again = |sent: &Value| only_example(&collection_from_model(&read(sent)));
    assert_eq!(again(&sent), example);

    sent["item"][0]["response"][0]["body"] = "rewritten elsewhere".into();
    let changed = again(&sent).response;
    assert_eq!(
        (changed.body.as_str(), changed.base64),
        ("rewritten elsewhere", false)
    );
}

#[test]
fn an_ordinary_example_gets_no_extra_key() {
    let example = ExampleDoc {
        id: "e-1".into(),
        ..ExampleDoc::default()
    };
    let sent = collection_to_model(&collection_with(example)).to_value();
    assert_eq!(sent["item"][0]["response"][0].get("x-s1post"), None);
}

#[test]
fn settings_keep_values_they_do_not_understand() {
    let odd = json!({
        "strictSSL": "maybe",
        "maxRedirects": -1,
        "protocolVersion": "http3",
        "tlsCipherSelection": [1],
        "followRedirects": "false"
    });
    let collection =
        read(&json!({ "info": { "name": "x" }, "item": [], "protocolProfileBehavior": odd }));
    let tree = collection_from_model(&collection);
    let Doc::Collection(doc) = tree.doc.as_ref() else {
        panic!("not a collection");
    };
    let expected = SendSettings {
        follow_redirects: Some(false),
        other: json!({
            "strictSSL": "maybe",
            "maxRedirects": -1,
            "protocolVersion": "http3",
            "tlsCipherSelection": [1]
        })
        .as_object()
        .unwrap()
        .clone(),
        ..SendSettings::default()
    };
    assert_eq!(doc.settings, expected);
}

#[test]
fn headers_of_parents_are_sent_unless_the_child_has_its_own() {
    let request = |headers: Vec<Field>| {
        Tree::leaf(Doc::Request(Box::new(RequestDoc {
            headers,
            ..RequestDoc::default()
        })))
    };
    let off = |name: &str| Field {
        enabled: false,
        ..Field::new(name, "")
    };
    let tree = Tree {
        id: "c".into(),
        doc: Arc::new(Doc::Collection(CollectionDoc {
            headers: vec![
                Field::new("X-Base", "base"),
                Field::new("X-Shared", "base"),
                off("X-Off"),
            ],
            ..CollectionDoc::default()
        })),
        children: vec![
            request(vec![]),
            request(vec![off("x-base"), Field::new("X-Own", "1")]),
            Tree {
                id: "f".into(),
                doc: Arc::new(Doc::Folder(FolderDoc {
                    headers: vec![Field::new("x-shared", "folder")],
                    ..FolderDoc::default()
                })),
                children: vec![request(vec![])],
            },
        ],
    };
    let collection = collection_to_model(&tree);
    let sent: Vec<String> = items(&collection)
        .iter()
        .map(|item| {
            let on = item
                .request
                .headers
                .iter()
                .filter(|header| !header.disabled);
            let pairs =
                on.map(|header| format!("{}={}", header.key, header.value.as_deref().unwrap()));
            pairs.collect::<Vec<_>>().join(" ")
        })
        .collect();
    assert_eq!(
        sent,
        [
            "X-Base=base X-Shared=base",
            "X-Shared=base X-Own=1",
            "X-Base=base x-shared=folder"
        ]
    );
}

#[test]
fn a_single_request_can_run_alone() {
    let tree = Tree::leaf(Doc::Request(Box::new(RequestDoc {
        name: "Alone".into(),
        auth: Some(AuthDoc {
            kind: "none".into(),
            ..AuthDoc::default()
        }),
        ..RequestDoc::default()
    })));
    let collection = collection_to_model(&tree);
    let items = items(&collection);
    assert_eq!(items[0].id.as_ref(), Some(&tree.id));
    assert_eq!(items[0].request.auth.as_ref().unwrap().kind, "noauth");
}

#[test]
fn environment_survives_the_trip() {
    let file = json!({
        "id": "e-1",
        "name": "Thử",
        "values": [
            { "key": "base", "value": "https://a.test", "type": "default", "enabled": true },
            { "key": "token", "value": "x", "type": "secret", "enabled": false }
        ],
        "_postman_variable_scope": "environment"
    });
    let scope = parse_scope(file.to_string().as_bytes()).unwrap();
    let doc = environment_from_scope(&scope);
    assert!(doc.variables[1].secret);
    assert!(!doc.variables[1].enabled);
    let again = scope_from_environment(Some("e-1"), &doc);
    assert_eq!(environment_from_scope(&again), doc);
    assert_eq!(again.id.as_deref(), Some("e-1"));
    let pairs: BTreeMap<_, _> = again
        .values
        .iter()
        .map(|variable| (variable.key.as_str(), variable.value.clone()))
        .collect();
    assert_eq!(pairs["base"], "https://a.test");
}

#[test]
fn imported_collection_is_the_same_after_reading_it_back_from_disk() {
    let dir = tempfile::tempdir().unwrap();
    let mut workspace = Workspace::create(dir.path(), "Dự án").unwrap();
    let tree = collection_from_model(&read(&full_collection()));
    let id = workspace.insert(&tree, &Place::default()).unwrap();
    let again = Workspace::open(dir.path()).unwrap();
    assert_eq!(again.tree(&id).unwrap(), tree);
}

/// Runs with real collections downloaded elsewhere: `S1POST_COLLECTIONS=<folder> cargo test -p
/// s1post-store --test convert -- --ignored`
#[test]
#[ignore = "needs a folder of real collections"]
fn real_collections_keep_every_request() {
    let folder = std::env::var("S1POST_COLLECTIONS").expect("set S1POST_COLLECTIONS");
    let mut read_count = 0;
    let mut wrong = vec![];
    for path in json_files(std::path::Path::new(&folder)) {
        let Ok(before) = Collection::parse(&std::fs::read(&path).unwrap()) else {
            continue;
        };
        read_count += 1;
        let tree = collection_from_model(&before);
        let after = collection_to_model(&tree);
        if let Some(problem) = first_difference(&before, &after) {
            wrong.push(format!("{}: {problem}", path.display()));
        }
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::create(dir.path(), "x").unwrap();
        let id = workspace.insert(&tree, &Place::default()).unwrap();
        let loaded = Workspace::open(dir.path()).unwrap().tree(&id).unwrap();
        if collection_to_model(&loaded) != collection_to_model(&workspace.tree(&id).unwrap()) {
            wrong.push(format!(
                "{}: reading back from disk differs",
                path.display()
            ));
        }
    }
    println!("{read_count} collections, {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn json_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = vec![];
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(json_files(&path));
        } else if path.extension().is_some_and(|kind| kind == "json") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn first_difference(before: &Collection, after: &Collection) -> Option<String> {
    let (old, new) = (items(before), items(after));
    if old.len() != new.len() {
        return Some(format!("{} requests became {}", old.len(), new.len()));
    }
    old.iter().zip(&new).find_map(|(old, new)| {
        let pairs = |item: &Item| -> Vec<_> {
            let rows = |list: &[s1post_model::Param]| -> Vec<_> {
                list.iter()
                    .map(|row| (row.key.clone(), row.value.clone(), row.disabled))
                    .collect()
            };
            vec![rows(&item.request.headers), rows(&item.request.url.query)]
        };
        let raw = |item: &Item| {
            let body = item.request.body.as_ref();
            body.filter(|body| !body.disabled && body.mode.is_some())
                .map(|body| (body.mode.clone(), body.raw.clone().unwrap_or_default()))
        };
        let scripts = |item: &Item| {
            [Listen::PreRequest, Listen::Test].map(|listen| -> String {
                let run = item.events.iter().filter(|event| !event.disabled);
                let mine = run.filter(|event| event.listen == listen);
                // Joining several scripts changes where the line breaks are, so only the text is
                // compared.
                mine.flat_map(|event| event.source.split_whitespace())
                    .collect()
            })
        };
        // A few files write URL parts that disagree with each other, so there is no correct URL to
        // compare with.
        let url = &old.request.url;
        let mangled = [&url.protocol, &url.host].iter().any(|part| {
            part.as_deref()
                .is_some_and(|text| text.contains([':', '?']))
        });
        let checks = [
            ("name", old.name == new.name),
            ("method", old.request.method == new.request.method),
            ("URL", url.text() == new.request.url.text() || mangled),
            ("headers and params", pairs(old) == pairs(new) || mangled),
            ("auth", old.request.auth == new.request.auth),
            ("body", raw(old) == raw(new)),
            ("script", scripts(old) == scripts(new)),
        ];
        checks.iter().find(|(_, same)| !same).map(|(what, _)| {
            let urls = [old, new].map(|item| item.request.url.text());
            format!("request {:?} differs in {what}: {urls:?}", old.name)
        })
    })
}

#[test]
fn the_url_processor_choice_is_read_and_written_as_our_own_key() {
    for (rules, key) in [(UrlRules::Old, "old"), (UrlRules::New, "new")] {
        let settings = SendSettings {
            url_rules: Some(rules),
            ..SendSettings::default()
        };
        assert_eq!(settings_to_model(&settings).0["urlProcessor"], json!(key));
        let sent = json!({
            "info": {"name": "C", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
            "protocolProfileBehavior": {"urlProcessor": key},
            "item": [],
        });
        let tree = collection_from_model(&read(&sent));
        let Doc::Collection(doc) = tree.doc.as_ref() else {
            panic!("not a collection");
        };
        assert_eq!(doc.settings, settings);
    }
}
