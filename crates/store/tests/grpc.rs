//! A gRPC item sits in a collection like any request.

mod support;

use std::fs;

use s1post_store::{Doc, GrpcDefinition, GrpcDoc, Kind, collection_to_model};
use support::{Shop, text_of};

const CREATE: &str = r#"kind: grpc
id: place-order
name: Place order
order: 1000
url: "{{shop}}"
method: shop.v1.Orders/Create
definition:
  files:
  - proto/shop.proto
  importPaths:
  - proto/vendor
messages:
- text: "{ \"customer_name\": \"{{khach}}\" }"
- name: Edit address
  text: "{}"
metadata:
- name: x-request-id
  value: "{{$guid}}"
auth:
  type: bearer
  token: "{{token}}"
options:
  deadlineMs: 5000
  serverName: internal.example.com
  showDefaults: true
  maxMessageMb: 16
settings:
  verifyTls: false
note: keep this
"#;

#[test]
fn a_grpc_file_keeps_every_field_and_does_not_change_a_byte() {
    let mut shop = Shop::new();
    fs::write(shop.dir().join("place-order.yaml"), CREATE).unwrap();
    shop.workspace.reload().unwrap();
    let id = shop.workspace.get(shop.collection()).unwrap().children[0].clone();
    let entry = shop.workspace.get(&id).unwrap();
    assert_eq!((entry.problem.clone(), entry.kind), (None, Kind::Grpc));
    let Doc::Grpc(doc) = entry.doc.as_ref() else {
        panic!("not gRPC: {:?}", entry.doc);
    };
    assert_eq!(doc.method, "shop.v1.Orders/Create");
    assert_eq!(doc.messages[1].name, "Edit address");
    assert_eq!(doc.options.max_message_mb, Some(16));
    assert_eq!(entry.doc.common().unwrap().headers[0].name, "x-request-id");
    let revision = entry.revision.clone();
    let doc = (*entry.doc).clone();
    shop.workspace.save(&id, doc, Some(&revision)).unwrap();
    assert_eq!(text_of(&shop.dir().join("place-order.yaml")), CREATE);
}

#[test]
fn a_new_grpc_item_writes_only_what_was_filled_in_and_a_folder_shares_definitions() {
    let mut shop = Shop::new();
    let id = shop.add(Doc::Grpc(Box::new(GrpcDoc {
        name: "New".into(),
        url: "grpc://localhost:50051".into(),
        definition: Some(GrpcDefinition {
            reflection: true,
            ..GrpcDefinition::default()
        }),
        ..GrpcDoc::default()
    })));
    let text = text_of(&shop.workspace.get(&id).unwrap().path);
    assert!(text.starts_with("kind: grpc\n"), "{text}");
    for absent in ["messages", "metadata", "options", "settings", "files"] {
        assert!(!text.contains(absent), "{text}");
    }
    assert!(text.contains("reflection: true"), "{text}");

    let collection = shop.collection().to_owned();
    let mut doc = (*shop.workspace.get(&collection).unwrap().doc).clone();
    let Doc::Collection(group) = &mut doc else {
        unreachable!()
    };
    group.grpc.definition = Some(GrpcDefinition {
        files: vec!["proto".into()],
        ..GrpcDefinition::default()
    });
    shop.workspace.save(&collection, doc, None).unwrap();
    let text = text_of(&shop.workspace.get(&collection).unwrap().path);
    assert!(
        text.contains("grpc:\n  definition:\n    files:\n    - proto\n"),
        "{text}"
    );
    // The engine takes gRPC items, the exported JSON file does not.
    let tree = shop.workspace.tree(&collection).unwrap();
    let model = collection_to_model(&tree);
    let Some(s1post_model::Node::Item(item)) = model.nodes.first() else {
        panic!("the gRPC item is missing");
    };
    assert_eq!(item.call.as_ref().unwrap().kind, "grpc");
    assert_eq!(model.to_value()["item"], serde_json::json!([]));
}
