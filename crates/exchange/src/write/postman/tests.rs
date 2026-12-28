use s1post_store::{
    BodyDoc, BodyKind, CollectionDoc, Doc, EnvironmentDoc, ExampleDoc, ExampleResponse, Field,
    FolderDoc, LinkDoc, ProxyChoice, RequestDoc, RunConfig, SavedBody, Scripts, SendSettings, Tree,
    UrlRules, VariableDoc,
};
use serde_json::{Value, json};

use super::*;
use crate::{
    Alone, Format, Source,
    write::{
        Environment, OmissionNote,
        testing::{auth, collection, folder, request, socket, text, tree, write},
    },
};

fn secret(name: &str) -> VariableDoc {
    VariableDoc {
        secret: true,
        ..VariableDoc::new(name, "")
    }
}

/// `blank` is the value of a header with no text.
fn shop(blank: Option<&str>) -> Tree {
    let doc = CollectionDoc {
        name: "Cửa hàng 😀".into(),
        auth: Some(auth("bearer", &[("token", "{{token}}")])),
        variables: vec![VariableDoc::new("base", "http://a.vn"), secret("token")],
        scripts: Scripts {
            before_request: "// trước".into(),
            after_response: String::new(),
        },
        ..CollectionDoc::default()
    };
    let order = RequestDoc {
        name: "Tạo đơn".into(),
        method: "POST".into(),
        url: "{{base}}/orders".into(),
        headers: vec![Field {
            value: blank.map(str::to_owned),
            ..Field::new("X-Trống", "")
        }],
        body: BodyDoc {
            kind: BodyKind::Json,
            text: "{\n  \"sl\": 9007199254740993\n}".into(),
            ..BodyDoc::default()
        },
        ..RequestDoc::default()
    };
    let children = vec![
        folder("f", "Đơn", vec![request("r1", order)]),
        request(
            "r2",
            RequestDoc {
                name: "Xem".into(),
                url: "{{base}}/x".into(),
                params: vec![Field::new("q", "1")],
                ..RequestDoc::default()
            },
        ),
    ];
    collection("c", doc, children)
}

fn one(tree: Tree) -> Export {
    Export {
        workspace: "Kho".into(),
        collections: vec![tree],
        ..Export::default()
    }
}

fn json_of(output: &Output, path: &str) -> Value {
    serde_json::from_str(&text(output, path)).unwrap()
}

const FILE: &str = "Cửa hàng 😀.postman_collection.json";

fn read_back(text: &str) -> crate::Bundle {
    let source = Source {
        name: "x.json",
        bytes: text.as_bytes(),
    };
    let none = serde_json::Map::new();
    let format = crate::postman::PostmanCollection;
    format
        .read(&source, &Chosen::new(&[], &none), &Alone)
        .unwrap()
}

#[test]
fn a_collection_is_written_the_way_postman_reads_it() {
    let output = write(&Collections, &one(shop(None)), json!({}));
    assert_eq!(output.files.len(), 1);
    let written = json_of(&output, FILE);
    assert_eq!(written["info"]["name"], "Cửa hàng 😀");
    assert_eq!(
        written["info"]["schema"],
        "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
    );
    assert_eq!(written["item"][0]["name"], "Đơn");
    assert_eq!(written["item"][1]["name"], "Xem");
    // The v2.1 schema rejects type "secret" on collection variables, and a header must have a value.
    assert_eq!(
        written["variable"][1],
        json!({ "key": "token", "value": "", "secret": true })
    );
    let sent = &written["item"][0]["item"][0]["request"];
    assert_eq!(sent["header"][0]["value"], "");
    let back = read_back(&text(&output, FILE));
    assert_eq!(back.collections, [shop(Some(""))]);
}

#[test]
fn writing_the_same_data_twice_gives_the_same_bytes() {
    let first = write(&Collections, &one(shop(None)), json!({}));
    assert_eq!(first, write(&Collections, &one(shop(None)), json!({})));
    let body = text(&first, FILE);
    assert!(body.starts_with("{\n\t\"info\": {\n\t\t"), "{body}");
    assert!(body.ends_with("}\n"));
    assert_eq!(first.omissions, []);
}

#[test]
fn environments_are_merged_with_what_they_inherit_and_globals_have_their_own_file() {
    let base = EnvironmentDoc {
        name: "Gốc".into(),
        variables: vec![
            VariableDoc::new("host", "a.vn"),
            VariableDoc::new("port", "80"),
        ],
        ..EnvironmentDoc::default()
    };
    let child = EnvironmentDoc {
        name: "Thử".into(),
        extends: Some("e-goc".into()),
        careful: true,
        variables: vec![VariableDoc::new("port", "8080"), secret("khóa")],
        ..EnvironmentDoc::default()
    };
    let export = Export {
        workspace: "Kho".into(),
        environments: vec![
            Environment {
                id: "e-thu".into(),
                doc: child,
                chosen: true,
            },
            Environment {
                id: "e-goc".into(),
                doc: base,
                chosen: false,
            },
        ],
        globals: Some(EnvironmentDoc {
            variables: vec![VariableDoc::new("chung", "1")],
            ..EnvironmentDoc::default()
        }),
        ..Export::default()
    };
    let output = write(&Collections, &export, json!({}));
    assert_eq!(output.files.len(), 2);
    let environment = json_of(&output, "Thử.postman_environment.json");
    assert_eq!(environment["id"], "e-thu");
    assert_eq!(environment["_postman_variable_scope"], "environment");
    assert_eq!(environment.get("_postman_exported_at"), None);
    assert_eq!(
        environment["values"],
        json!([
            { "key": "host", "value": "a.vn", "type": "default", "enabled": true },
            { "key": "port", "value": "8080", "type": "default", "enabled": true },
            { "key": "khóa", "value": "", "type": "secret", "enabled": true },
        ])
    );
    let globals = json_of(&output, "Kho.postman_globals.json");
    assert_eq!(globals["_postman_variable_scope"], "globals");
    let said: Vec<String> = output.omissions.iter().map(|one| one.note.text()).collect();
    assert_eq!(output.omissions[0].item, "e-thu");
    assert!(said[0].contains("“Gốc”"), "{said:?}");
    assert!(said[1].contains("production environment mark"), "{said:?}");
}

fn says(output: &Output, item: &str, part: &str) {
    let found = output
        .omissions
        .iter()
        .any(|one| one.item == item && one.note.text().contains(part));
    assert!(found, "{item}: missing “{part}” in {:#?}", output.omissions);
}

#[test]
fn what_postman_cannot_hold_is_named_item_by_item() {
    let doc = CollectionDoc {
        name: "C".into(),
        headers: vec![Field::new("X-Chung", "1")],
        environments: vec!["e".into()],
        runs: vec![RunConfig {
            name: "Chạy đêm".into(),
            ..RunConfig::default()
        }],
        tags: vec!["khói".into()],
        extra: serde_json::from_value(json!({ "tu_ghi": 1 })).unwrap(),
        ..CollectionDoc::default()
    };
    let login = RequestDoc {
        name: "Đăng nhập".into(),
        url: "{{base}}/{{?Mã OTP}}".into(),
        auth: Some(auth("loginRequest", &[("request", "r2")])),
        saved_bodies: vec![SavedBody::default()],
        examples: vec![ExampleDoc {
            id: "v".into(),
            baseline: true,
            ..ExampleDoc::default()
        }],
        ..RequestDoc::default()
    };
    let signed = RequestDoc {
        name: "Ký".into(),
        link: Some(LinkDoc {
            to: "r1".into(),
            own: vec![],
        }),
        auth: Some(auth("awsv4", &[("profile", "công ty"), ("region", "r")])),
        headers: vec![Field::new("X-Key", "{{vault:Khóa Stripe}}")],
        body: BodyDoc {
            kind: BodyKind::File,
            file: "./ảnh.png".into(),
            ..BodyDoc::default()
        },
        ..RequestDoc::default()
    };
    let inner = tree(
        "f",
        Doc::Folder(FolderDoc {
            name: "F".into(),
            headers: vec![Field::new("X-F", "2")],
            ..FolderDoc::default()
        }),
        vec![request("r2", signed)],
    );
    let export = one(collection("c", doc, vec![request("r1", login), inner]));
    let output = write(&Collections, &export, json!({}));
    says(&output, "c", "header");
    says(&output, "c", "Chạy đêm");
    says(&output, "c", "linked environments");
    says(&output, "c", "khói");
    says(&output, "c", "tu_ghi");
    says(&output, "f", "header");
    says(&output, "r1", "login request");
    says(&output, "r1", "{{?Mã OTP}}");
    says(&output, "r1", "saved bodies");
    says(&output, "r1", "comparison baseline");
    says(&output, "r2", "link");
    says(&output, "r2", "AWS profile");
    says(&output, "r2", "Khóa Stripe");
    says(&output, "r2", "./ảnh.png");

    let written = json_of(&output, "C.postman_collection.json");
    let login = &written["item"][0]["request"];
    assert_eq!(login["auth"], json!({ "type": "noauth" }));
    let signed = &written["item"][1]["item"][0]["request"];
    assert!(!signed["auth"].to_string().contains("profile"));
    // Shared headers are already in each request.
    assert_eq!(signed["header"][0]["key"], "X-Chung");
    assert_eq!(signed["header"][1]["key"], "X-F");
    assert_eq!(signed["header"][2]["value"], "{{vault-Khóa Stripe}}");
    assert_eq!(
        written["variable"],
        json!([{ "key": "vault-Khóa Stripe", "value": "", "secret": true }])
    );
}

#[test]
fn what_environments_and_globals_use_of_ours_is_named_too() {
    let export = Export {
        environments: vec![Environment {
            id: "e".into(),
            doc: EnvironmentDoc {
                name: "Thử".into(),
                variables: vec![
                    VariableDoc::new("khoa", "{{vault:Khóa Stripe}}"),
                    VariableDoc::new("ma", "{{?Mã OTP}}"),
                ],
                ..EnvironmentDoc::default()
            },
            chosen: true,
        }],
        globals: Some(EnvironmentDoc {
            variables: vec![VariableDoc {
                secret: true,
                ..VariableDoc::new("pin", "{{vault:Mã két}}")
            }],
            ..EnvironmentDoc::default()
        }),
        ..Export::default()
    };
    let output = write(&Collections, &export, json!({}));
    says(&output, "e", "Khóa Stripe");
    says(&output, "e", "{{?Mã OTP}}");
    says(&output, "globals", "Mã két");
}

#[test]
fn headers_of_saved_responses_keep_their_description() {
    let header = Field {
        description: "Máy chủ cho giữ bao lâu".into(),
        ..Field::new("Cache-Control", "no-store")
    };
    let asked = RequestDoc {
        name: "Xem".into(),
        url: "http://a.vn/x".into(),
        examples: vec![ExampleDoc {
            id: "v".into(),
            name: "Được".into(),
            response: ExampleResponse {
                status: 200,
                headers: vec![header.clone()],
                ..ExampleResponse::default()
            },
            ..ExampleDoc::default()
        }],
        ..RequestDoc::default()
    };
    let export = one(collection(
        "c",
        CollectionDoc {
            name: "C".into(),
            ..CollectionDoc::default()
        },
        vec![request("r", asked)],
    ));
    let output = write(&Collections, &export, json!({}));
    let back = read_back(&text(&output, "C.postman_collection.json"));
    let Doc::Request(asked) = back.collections[0].children[0].doc.as_ref() else {
        panic!("lost the request");
    };
    assert_eq!(asked.examples[0].response.headers, [header]);
}

#[test]
fn a_vault_mark_that_is_never_sent_stays_as_written() {
    let script = "// Viết {{vault:...}} trong ô cần khóa";
    let asked = RequestDoc {
        name: "Xem".into(),
        url: "http://a.vn/x".into(),
        description: "Khóa ở {{vault:khóa}}".into(),
        scripts: Scripts {
            before_request: script.into(),
            after_response: String::new(),
        },
        ..RequestDoc::default()
    };
    let export = one(collection(
        "c",
        CollectionDoc {
            name: "C".into(),
            ..CollectionDoc::default()
        },
        vec![request("r", asked)],
    ));
    let output = write(&Collections, &export, json!({}));
    let written = text(&output, "C.postman_collection.json");
    assert!(written.contains(script) && written.contains("Khóa ở {{vault:khóa}}"));
    assert!(!written.contains("vault-"), "{written}");
    assert_eq!(output.omissions, []);
}

#[test]
fn a_saved_proxy_is_neither_written_nor_taken_from_a_file() {
    let doc = CollectionDoc {
        name: "C".into(),
        settings: SendSettings {
            proxy: Some(ProxyChoice::Direct),
            ..SendSettings::default()
        },
        ..CollectionDoc::default()
    };
    let output = write(
        &Collections,
        &one(tree("c", Doc::Collection(doc), vec![])),
        json!({}),
    );
    let written = json_of(&output, "C.postman_collection.json");
    assert_eq!(written.get("protocolProfileBehavior"), None);
    says(&output, "c", "proxy");

    let mut source = written;
    source["protocolProfileBehavior"] = json!({
        "s1postProxy": { "mode": "custom", "url": "kẻ-lạ.test:8080" }
    });
    let read = read_back(&source.to_string());
    let Doc::Collection(doc) = &*read.collections[0].doc else {
        panic!("reading back must give a collection");
    };
    assert_eq!(doc.settings, SendSettings::default());
}

#[test]
fn leftovers_the_schema_rejects_are_not_written_back() {
    let source = json!({
        "info": {
            "name": "Cũ",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
            "version": null
        },
        "auth": { "type": "bearer", "bearer": [], "basic": null },
        "item": [{ "name": "F", "item": [], "variable": null, "protocolProfileBehavior": [] }]
    });
    let read = read_back(&source.to_string());
    let output = write(&Collections, &one(read.collections[0].clone()), json!({}));
    let written = json_of(&output, "Cũ.postman_collection.json");
    assert_eq!(written["info"].get("version"), None);
    assert_eq!(written["item"][0].get("protocolProfileBehavior"), None);
    assert_eq!(written["item"][0].get("variable"), None);
    assert_eq!(written["auth"].get("basic"), None);
}

#[test]
fn every_request_that_uses_the_same_vault_item_is_rewritten() {
    let asked = |id: &str| {
        let doc = RequestDoc {
            name: id.into(),
            url: "http://a.vn/?k={{vault:khóa}}".into(),
            ..RequestDoc::default()
        };
        request(id, doc)
    };
    let doc = CollectionDoc {
        name: "C".into(),
        ..CollectionDoc::default()
    };
    let export = one(collection("c", doc, vec![asked("a"), asked("b")]));
    let output = write(&Collections, &export, json!({}));
    let written = text(&output, "C.postman_collection.json");
    assert!(!written.contains("{{vault:"), "{written}");
}

/// A dropped item leaves nothing in the file: no name, no vault variable, no warning about a field
/// that stayed on this machine.
#[test]
fn a_websocket_stays_out_of_the_file_and_is_named() {
    let children = vec![
        folder("f", "Trực tiếp", vec![socket("ws")]),
        request(
            "r",
            RequestDoc {
                name: "Xem".into(),
                url: "https://a.vn".into(),
                ..RequestDoc::default()
            },
        ),
    ];
    let doc = CollectionDoc {
        name: "Kho".into(),
        ..CollectionDoc::default()
    };
    let export = Export {
        collections: vec![collection("c", doc, children)],
        ..Export::default()
    };
    let output = write(&Collections, &export, json!({}));
    let file = text(&output, "Kho.postman_collection.json");
    for left in ["gia.vn", "Giá trực tiếp", "vault"] {
        assert!(!file.contains(left), "{left}: {file}");
    }
    assert!(
        file.contains("Trực tiếp") && file.contains("https://a.vn"),
        "{file}"
    );
    let note = OmissionNote::ItemNotWritten {
        kind: "WebSocket".into(),
    };
    assert_eq!(
        output.omissions,
        [Omission {
            item: "ws".into(),
            note
        }]
    );
    assert!(!Collections.holds(&socket("ws").doc, "/headers/0/value"));
}

#[test]
fn the_old_url_processor_is_left_out_and_said_so() {
    let doc = RequestDoc {
        name: "Cũ".into(),
        url: "http://a.vn".into(),
        settings: SendSettings {
            url_rules: Some(UrlRules::Old),
            ..SendSettings::default()
        },
        ..RequestDoc::default()
    };
    let named = CollectionDoc {
        name: "C".into(),
        ..CollectionDoc::default()
    };
    let tree = collection("c", named, vec![request("r", doc)]);
    let output = write(&Collections, &one(tree), json!({}));
    assert!(!text(&output, "C.postman_collection.json").contains("urlProcessor"));
    let notes: Vec<_> = output.omissions.iter().map(|one| &one.note).collect();
    assert_eq!(notes, [&OmissionNote::OldUrlRules]);
}
