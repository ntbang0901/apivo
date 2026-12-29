//! Item kinds other than HTTP sit in a collection like any request.

mod support;

use std::{collections::HashSet, fs};

use s1post_store::{
    Doc, Field, Kind, PayloadKind, RunConfig, StoreError, Tree, WebSocketDoc, Workspace,
    collection_to_model, merge, passed_over, picks,
};
use support::{Shop, request, text_of};

const PRICES: &str = r#"kind: websocket
id: live-prices
name: Live prices
order: 1000
url: wss://{{host}}/prices/:code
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
  name: Sign up
  type: text
  text: ping
connection:
  protocols:
  - prices.v2
  reconnectAttempts: 5
note: keep this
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
        other => panic!("not a WebSocket: {other:?}"),
    }
}

#[test]
fn a_websocket_file_keeps_every_field_and_does_not_change_a_byte() {
    let (mut shop, id) = with_file("prices.yaml", PRICES);
    let entry = shop.workspace.get(&id).unwrap();
    assert_eq!(entry.problem, None);
    assert_eq!(entry.kind, Kind::WebSocket);
    let doc = socket(&shop, &id);
    assert_eq!(doc.message.kind, PayloadKind::Json);
    assert_eq!(doc.messages[0].name, "Sign up");
    assert_eq!(doc.connection.protocols, ["prices.v2"]);
    assert_eq!(doc.connection.reconnect_attempts, Some(5));
    let revision = entry.revision.clone();
    let doc = (*entry.doc).clone();
    shop.workspace.save(&id, doc, Some(&revision)).unwrap();
    assert_eq!(text_of(&shop.dir().join("prices.yaml")), PRICES);
}

#[test]
fn a_new_websocket_writes_only_what_was_filled_in() {
    let mut shop = Shop::new();
    let id = shop.add(Doc::WebSocket(Box::new(WebSocketDoc {
        name: "Empty".into(),
        ..WebSocketDoc::default()
    })));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    assert_eq!(
        text_of(&path),
        format!("kind: websocket\nid: {id}\nname: Empty\norder: 1000\nurl: \"\"\n")
    );
}

#[test]
fn an_unknown_kind_is_reported_and_never_overwritten() {
    let text = "kind: odd\nid: x\nname: Odd\nurl: a\n";
    let (mut shop, id) = with_file("odd.yaml", text);
    let entry = shop.workspace.get(&id).unwrap();
    assert_eq!(entry.kind, Kind::Request);
    let message = &entry.problem.as_ref().unwrap().message;
    assert_eq!(message, "this app version cannot open the kind \"odd\"");
    let doc = (*entry.doc).clone();
    let saved = shop.workspace.save(&id, doc, None);
    assert!(matches!(saved, Err(StoreError::Broken(_))), "{saved:?}");
    shop.workspace.add(request("Other"), &shop.root()).unwrap();
    assert_eq!(text_of(&shop.dir().join("odd.yaml")), text);
}

#[test]
fn a_broken_file_keeps_the_kind_it_says() {
    let (shop, id) = with_file("broken.yaml", "kind: websocket\nid: h\nurl: [a, b]\n");
    let entry = shop.workspace.get(&id).unwrap();
    assert!(entry.problem.is_some());
    assert_eq!(entry.kind, Kind::WebSocket);
    assert_eq!(entry.doc.kind(), Kind::WebSocket);

    let conflict = "kind: websocket\n<<<<<<< HEAD\nurl: a\n=======\nurl: b\n>>>>>>> x\n";
    let (shop, id) = with_file("conflict.yaml", conflict);
    assert_eq!(shop.workspace.get(&id).unwrap().kind, Kind::WebSocket);
}

#[test]
fn a_broken_file_is_still_the_same_item_after_being_away_for_a_moment() {
    let mut shop = Shop::new();
    let id = shop.add(request("Order"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    let text = text_of(&path);
    // Git deletes a file before writing it again, and the folder may be read in between.
    fs::remove_file(&path).unwrap();
    shop.workspace.reload().unwrap();
    let conflict = "<<<<<<< HEAD\nmethod: PUT\n=======\nmethod: PATCH\n>>>>>>> x\n";
    fs::write(&path, format!("{text}{conflict}")).unwrap();
    shop.workspace.reload().unwrap();
    assert!(shop.workspace.get(&id).unwrap().problem.is_some());

    // When both sides changed the ID nothing says which one is right.
    let twice = "<<<<<<< HEAD\nid: a\n=======\nid: b\n>>>>>>> x\n";
    let (shop, id) = with_file("twice.yaml", twice);
    assert!(shop.workspace.get(&id).unwrap().problem.is_some());
    assert!(id != "a" && id != "b", "{id}");
}

#[test]
fn the_kind_follows_the_file_when_it_changes_outside() {
    let mut shop = Shop::new();
    let id = shop.add(request("Change kind"));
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
    // A request copy still being edited must not overwrite a file that became another kind.
    assert!(shop.workspace.save(&id, old, Some(&revision)).is_err());
    assert_eq!(text_of(&path), text);
}

#[test]
fn a_websocket_moves_copies_and_goes_through_the_trash_like_a_request() {
    let (mut shop, id) = with_file("prices.yaml", PRICES);
    let folder = shop.add(support::folder("Inner"));
    shop.workspace
        .relocate(std::slice::from_ref(&id), &shop.inside(&folder))
        .unwrap();
    assert_eq!(shop.names(&folder), ["Live prices"]);

    let copy = shop.workspace.duplicate(&id, "Copy").unwrap();
    assert_eq!(socket(&shop, &copy).messages, socket(&shop, &id).messages);
    assert_eq!(shop.names(&folder), ["Live prices", "Copy"]);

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
    assert_eq!(socket(&shop, &id).name, "Live prices");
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
    mine.set_name("Edited");
    let merged = merge(&base, &mine, &websocket).unwrap();
    assert_eq!(merged.doc, mine);
    assert_eq!(merged.conflicts, ["kind"]);
    // Nothing edited yet, so just take the version in the file.
    let merged = merge(&base, &base, &websocket).unwrap();
    assert_eq!(merged.doc, websocket);
    assert!(merged.conflicts.is_empty());
}

#[test]
fn an_empty_subprotocol_list_leaves_the_typed_header_alone() {
    let asked = |protocols: &[&str]| {
        let mut doc = WebSocketDoc {
            headers: vec![Field::new("Sec-WebSocket-Protocol", "typed")],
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
    assert_eq!(asked(&[]), ["typed"]);
    assert_eq!(asked(&["", "  "]), ["typed"]);
    assert_eq!(asked(&[" chat ", ""]), ["chat"]);
}

#[test]
fn a_run_passes_over_what_it_cannot_send() {
    let (mut shop, _) = with_file("prices.yaml", PRICES);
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
        skip: vec!["live-prices".into()],
        ..RunConfig::default()
    };
    assert_eq!(passed_over(&tree, &wanted, &skipping), []);
}
