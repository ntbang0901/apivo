//! Loại mục không phải HTTP nằm trong collection như mọi request.

mod support;

use std::{collections::HashSet, fs};

use s1post_store::{
    Doc, Field, Kind, PayloadKind, RunConfig, StoreError, Tree, WebSocketDoc, Workspace,
    collection_to_model, merge, passed_over, picks,
};
use support::{Shop, request, text_of};

const PRICES: &str = r#"kind: websocket
id: gia-truc-tiep
name: Giá trực tiếp
order: 1000
url: wss://{{host}}/gia/:ma
params:
- name: nguon
  value: san-1
pathParams:
- name: ma
  value: VND
headers:
- name: Origin
  value: https://{{host}}
auth:
  type: bearer
  token: "{{token}}"
message:
  type: json
  text: "{ \"op\": \"sub\" }"
messages:
- id: "1"
  name: Đăng ký
  type: text
  text: ping
connection:
  protocols:
  - gia.v2
  reconnectAttempts: 5
ghiChu: giữ lại
"#;

fn with_file(name: &str, text: &str) -> (Shop, String) {
    let mut shop = Shop::new();
    fs::write(shop.dir().join(name), text).unwrap();
    shop.workspace.reload().unwrap();
    let id = shop.workspace.get(shop.collection()).unwrap().children[0].clone();
    (shop, id)
}

fn socket(shop: &Shop, id: &str) -> WebSocketDoc {
    match shop.workspace.get(id).unwrap().doc.as_ref() {
        Doc::WebSocket(doc) => WebSocketDoc::clone(doc),
        other => panic!("không phải WebSocket: {other:?}"),
    }
}

#[test]
fn a_websocket_file_keeps_every_field_and_does_not_change_a_byte() {
    let (mut shop, id) = with_file("gia.yaml", PRICES);
    let entry = shop.workspace.get(&id).unwrap();
    assert_eq!(entry.problem, None);
    assert_eq!(entry.kind, Kind::WebSocket);
    let doc = socket(&shop, &id);
    assert_eq!(doc.message.kind, PayloadKind::Json);
    assert_eq!(doc.messages[0].name, "Đăng ký");
    assert_eq!(doc.connection.protocols, ["gia.v2"]);
    assert_eq!(doc.connection.reconnect_attempts, Some(5));
    let revision = entry.revision.clone();
    let doc = (*entry.doc).clone();
    shop.workspace.save(&id, doc, Some(&revision)).unwrap();
    assert_eq!(text_of(&shop.dir().join("gia.yaml")), PRICES);
}

#[test]
fn a_new_websocket_writes_only_what_was_filled_in() {
    let mut shop = Shop::new();
    let id = shop.add(Doc::WebSocket(Box::new(WebSocketDoc {
        name: "Trống".into(),
        ..WebSocketDoc::default()
    })));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    assert_eq!(
        text_of(&path),
        format!("kind: websocket\nid: {id}\nname: Trống\norder: 1000\nurl: \"\"\n")
    );
}

#[test]
fn an_unknown_kind_is_reported_and_never_overwritten() {
    let text = "kind: la\nid: x\nname: Lạ\nurl: a\n";
    let (mut shop, id) = with_file("la.yaml", text);
    let entry = shop.workspace.get(&id).unwrap();
    assert_eq!(entry.kind, Kind::Request);
    let message = &entry.problem.as_ref().unwrap().message;
    assert_eq!(message, "bản app này chưa mở được loại \"la\"");
    let doc = (*entry.doc).clone();
    let saved = shop.workspace.save(&id, doc, None);
    assert!(matches!(saved, Err(StoreError::Broken(_))), "{saved:?}");
    shop.workspace.add(request("Khác"), &shop.root()).unwrap();
    assert_eq!(text_of(&shop.dir().join("la.yaml")), text);
}

#[test]
fn a_broken_file_keeps_the_kind_it_says() {
    let (shop, id) = with_file("hong.yaml", "kind: websocket\nid: h\nurl: [a, b]\n");
    let entry = shop.workspace.get(&id).unwrap();
    assert!(entry.problem.is_some());
    assert_eq!(entry.kind, Kind::WebSocket);
    assert_eq!(entry.doc.kind(), Kind::WebSocket);

    let conflict = "kind: websocket\n<<<<<<< HEAD\nurl: a\n=======\nurl: b\n>>>>>>> x\n";
    let (shop, id) = with_file("xung-dot.yaml", conflict);
    assert_eq!(shop.workspace.get(&id).unwrap().kind, Kind::WebSocket);
}

#[test]
fn the_kind_follows_the_file_when_it_changes_outside() {
    let mut shop = Shop::new();
    let id = shop.add(request("Đổi loại"));
    let entry = shop.workspace.get(&id).unwrap();
    let (path, old, revision) = (
        entry.path.clone(),
        (*entry.doc).clone(),
        entry.revision.clone(),
    );
    let text = text_of(&path).replace("kind: request", "kind: websocket");
    fs::write(&path, &text).unwrap();
    let change = shop.workspace.reload().unwrap();
    assert_eq!(change.changed, std::slice::from_ref(&id));
    assert_eq!(shop.workspace.get(&id).unwrap().kind, Kind::WebSocket);
    // Bản request đang sửa dở không được ghi đè file đã thành loại khác.
    assert!(shop.workspace.save(&id, old, Some(&revision)).is_err());
    assert_eq!(text_of(&path), text);
}

#[test]
fn a_websocket_moves_copies_and_goes_through_the_trash_like_a_request() {
    let (mut shop, id) = with_file("gia.yaml", PRICES);
    let folder = shop.add(support::folder("Trong"));
    shop.workspace
        .relocate(std::slice::from_ref(&id), &shop.inside(&folder))
        .unwrap();
    assert_eq!(shop.names(&folder), ["Giá trực tiếp"]);

    let copy = shop.workspace.duplicate(&id, "Bản sao").unwrap();
    assert_eq!(socket(&shop, &copy).messages, socket(&shop, &id).messages);
    assert_eq!(shop.names(&folder), ["Giá trực tiếp", "Bản sao"]);

    let trash = shop.trash();
    let removed = shop.workspace.remove(&id, &trash).unwrap();
    assert_eq!(removed.kind, Kind::WebSocket);
    let peek = Workspace::peek(&removed).unwrap();
    let kind = |id: &String| peek.get(id).unwrap().kind;
    assert_eq!(
        peek.collections().iter().map(kind).collect::<Vec<_>>(),
        [Kind::WebSocket]
    );
    shop.workspace
        .restore(&removed, &removed.place.clone())
        .unwrap();
    assert_eq!(socket(&shop, &id).name, "Giá trực tiếp");
    let outside = shop.workspace.relocate(&[id], &Default::default());
    assert!(outside.is_err());
}

#[test]
fn two_kinds_of_the_same_item_are_never_blended() {
    let websocket = Doc::WebSocket(Box::new(WebSocketDoc {
        name: "A".into(),
        url: "ws://a".into(),
        ..WebSocketDoc::default()
    }));
    let base = request("A");
    let mut mine = base.clone();
    mine.set_name("Đã sửa");
    let merged = merge(&base, &mine, &websocket).unwrap();
    assert_eq!(merged.doc, mine);
    assert_eq!(merged.conflicts, ["kind"]);
    // Chưa sửa gì thì lấy luôn bản trong file.
    let merged = merge(&base, &base, &websocket).unwrap();
    assert_eq!(merged.doc, websocket);
    assert!(merged.conflicts.is_empty());
}

#[test]
fn an_empty_subprotocol_list_leaves_the_typed_header_alone() {
    let asked = |protocols: &[&str]| {
        let mut doc = WebSocketDoc {
            headers: vec![Field::new("Sec-WebSocket-Protocol", "gõ-tay")],
            ..WebSocketDoc::default()
        };
        doc.connection.protocols = protocols.iter().map(|one| (*one).into()).collect();
        let request = Doc::WebSocket(Box::new(doc)).as_request().unwrap();
        let values = request
            .headers
            .into_iter()
            .filter_map(|header| header.value);
        values.collect::<Vec<_>>()
    };
    assert_eq!(asked(&[]), ["gõ-tay"]);
    assert_eq!(asked(&["", "  "]), ["gõ-tay"]);
    assert_eq!(asked(&[" chat ", ""]), ["chat"]);
}

#[test]
fn a_run_passes_over_what_it_cannot_send() {
    let (mut shop, _) = with_file("gia.yaml", PRICES);
    let http = shop.add(request("HTTP"));
    let tree: Tree = shop.workspace.tree(shop.collection()).unwrap();
    let wanted = HashSet::from([shop.collection()]);
    let config = RunConfig::default();
    let ids: Vec<_> = picks(&tree, &wanted, &config)
        .into_iter()
        .map(|pick| pick.id)
        .collect();
    assert_eq!(ids, [http]);
    assert_eq!(passed_over(&tree, &wanted, &config), [(Kind::WebSocket, 1)]);
    let model = collection_to_model(&tree);
    assert_eq!(model.nodes.len(), 1);
    let skipping = RunConfig {
        skip: vec!["gia-truc-tiep".into()],
        ..RunConfig::default()
    };
    assert_eq!(passed_over(&tree, &wanted, &skipping), []);
}
