//! Monitor và file định nghĩa trên đĩa thật, và những thứ bản app này không đặt được.

use std::fs;

use s1post_store::Workspace;
use s1post_sync::{MANIFEST, Node, Tracked, file_id};
use s1post_wire::Place;
use serde_json::json;

use crate::{
    mem::{Mem, User},
    server::Server,
    sim::{Client, Net},
};

fn top(kind: &str, content: serde_json::Value) -> Node {
    Node {
        kind: kind.into(),
        place: Place {
            parent: None,
            order: 0,
        },
        content: content.as_object().unwrap().clone(),
        broken: false,
    }
}

fn workspace() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::create(dir.path().join("kho"), "Thử").unwrap();
    (dir, ws)
}

#[test]
fn a_file_edited_from_outside_is_not_written_over() {
    let (_dir, mut ws) = workspace();
    let proto = ws.root().join("proto/shop.proto");
    fs::create_dir_all(proto.parent().unwrap()).unwrap();
    fs::write(&proto, "message A {}\n").unwrap();
    let monitor = ws.root().join("monitors/dem.yaml");
    fs::create_dir_all(monitor.parent().unwrap()).unwrap();
    fs::write(&monitor, "name: Đêm\n").unwrap();
    let mut tracked = Tracked::default();
    let seen = tracked.snapshot(&mut ws).unwrap();
    // Monitor viết tay không có ID thì được ghi ID vào, để đổi tên file không thành monitor khác.
    let id = ws.monitors()[0].id.clone();
    assert!(fs::read_to_string(&monitor).unwrap().contains(&id));

    fs::write(&proto, "message Typed {}\n").unwrap();
    fs::write(&monitor, format!("id: {id}\nname: Vừa gõ\n")).unwrap();
    ws.reload().unwrap();
    for id in [file_id("proto/shop.proto"), id] {
        let mut node = seen[&id].clone();
        let key = if node.kind == "file" { "text" } else { "name" };
        node.content.insert(key.into(), "from the server".into());
        assert!(tracked.put(&mut ws, &id, &node).is_err(), "{}", node.kind);
        let trash = ws.root().join("../trash");
        assert!(
            tracked.remove(&mut ws, &id, &trash).is_err(),
            "{}",
            node.kind
        );
    }
    assert_eq!(fs::read_to_string(&proto).unwrap(), "message Typed {}\n");
    assert!(fs::read_to_string(&monitor).unwrap().contains("Vừa gõ"));

    // Tên workspace cũng vậy.
    let manifest = ws.root().join("s1post.yaml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, text.replace("Thử", "Tên mới gõ")).unwrap();
    let node = seen[MANIFEST].clone();
    assert!(tracked.put(&mut ws, MANIFEST, &node).is_err());
}

#[test]
fn a_file_whose_name_changes_only_in_case_is_the_same_file() {
    let (_dir, mut ws) = workspace();
    let old = ws.root().join("proto/Api/Shop.proto");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(&old, "message A {}\n").unwrap();
    let mut tracked = Tracked::default();
    let seen = tracked.snapshot(&mut ws).unwrap();
    let id = file_id("proto/api/shop.proto");
    assert_eq!(seen[&id].content["name"], "proto/Api/Shop.proto");

    let mut node = seen[&id].clone();
    node.content
        .insert("name".into(), "proto/api/shop.proto".into());
    tracked.put(&mut ws, &id, &node).unwrap();
    assert_eq!(ws.shared_files().unwrap(), ["proto/api/shop.proto"]);
    assert_eq!(tracked.snapshot(&mut ws).unwrap()[&id], node);
}

fn settle(client: &mut Client<Mem>, server: &mut Server) {
    for _ in 0..60 {
        client.step(server, Net::Fine).unwrap();
        if client.quiet {
            return;
        }
    }
    panic!("{} không yên", client.name);
}

/// Server có thể đưa về thứ máy này không đặt được: loại của bản app mới hơn, hay một file với đường
/// dẫn đi ra ngoài `proto/`. Cả hai để chờ, và không được làm vòng ghép chạy mãi.
#[test]
fn what_cannot_be_placed_is_held_back_even_on_the_machine_that_has_it() {
    let mut server = Server::new();
    let mut an = Client::new("an", Mem::new(), 500, 500);
    let mut binh = Client::new("binh", Mem::new(), 500, 500);
    // Máy giả giữ được loại nào cũng được, như một máy chạy bản app mới hơn.
    let later = top("hologram", json!({ "kind": "hologram", "name": "Bản sau" }));
    an.disk.create("x-1", None, 0, &later.content);
    let outside = top(
        "file",
        json!({ "kind": "file", "name": "proto/../../evil.proto", "text": "x" }),
    );
    let bad = file_id("proto/../../evil.proto");
    an.disk.create(&bad, None, 0, &outside.content);
    let mock = json!({ "kind": "mock", "name": "Lạ", "files": { "../../evil.js": "x" } });
    an.disk.create("m-1", None, 0, &top("mock", mock).content);
    settle(&mut an, &mut server);
    settle(&mut binh, &mut server);
    let tree = binh.disk.tree();
    assert!(!tree.contains_key("m-1"), "{tree:?}");
    assert!(
        !tree.contains_key("x-1") && !tree.contains_key(&bad),
        "{tree:?}"
    );
    // Máy đang có chúng vẫn giữ nguyên.
    assert!(an.disk.tree().contains_key("x-1"));
}
