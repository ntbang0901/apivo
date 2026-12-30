//! A workspace written out of the server is the one that was put in.

use apivo_server::{
    ops::{backup, export},
    testing::TestServer,
};
use apivo_store::{CollectionDoc, Doc, EnvironmentDoc, FolderDoc, Place, RequestDoc, Workspace};
use apivo_sync::{Snapshot, Tracked, top_down};
use serde_json::{Value, json};

use crate::{
    binary::{command, text},
    support::push,
};

fn read(folder: &std::path::Path) -> Snapshot {
    let mut workspace = Workspace::open(folder).unwrap();
    let problems: Vec<_> = workspace
        .entries()
        .filter_map(|entry| entry.problem.as_ref())
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
    Tracked::default().snapshot(&mut workspace).unwrap()
}

/// A workspace with accents, emoji and names a file system would choke on.
fn shop(dir: &std::path::Path) -> Snapshot {
    let mut workspace = Workspace::create(dir, "Cửa hàng").unwrap();
    let collection = Doc::Collection(CollectionDoc {
        name: "API cửa hàng 📚".into(),
        ..CollectionDoc::default()
    });
    let collection = workspace.add(collection, &Place::default()).unwrap();
    let inside = Place {
        parent: Some(collection),
        index: None,
    };
    let folder = Doc::Folder(FolderDoc {
        name: "Sách: cũ / mới".into(),
        ..FolderDoc::default()
    });
    let folder = workspace.add(folder, &inside).unwrap();
    for name in ["Danh sách", "Danh sách", "CON", "..."] {
        let request = Doc::Request(Box::new(RequestDoc {
            name: name.into(),
            method: "POST".into(),
            url: "{{base}}/books?page=1".into(),
            ..RequestDoc::default()
        }));
        let place = Place {
            parent: Some(folder.clone()),
            index: None,
        };
        workspace.add(request, &place).unwrap();
    }
    let environment = Doc::Environment(EnvironmentDoc {
        name: "Máy thử".into(),
        ..EnvironmentDoc::default()
    });
    workspace.add(environment, &Place::default()).unwrap();
    read(dir)
}

async fn put_on(server: &TestServer, tree: &Snapshot) {
    let ops: Vec<Value> = top_down(tree)
        .iter()
        .map(|id| {
            let node = &tree[id];
            json!({ "id": id, "kind": node.kind, "content": node.content, "place": node.place })
        })
        .collect();
    let (status, body) = push(server, &server.owner, ops).await;
    assert_eq!(status, 200, "{body}");
    for op in body["ops"].as_array().unwrap() {
        assert!(op["done"].is_object(), "{op}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exported_workspace_opens_with_every_item_as_it_was() {
    let server = TestServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let put = shop(&dir.path().join("original"));
    assert!(put.len() >= 8, "{}", put.len());
    put_on(&server, &put).await;

    // From the running server's folder, by name, and from a backup of it.
    let file = dir.path().join("all.apivobackup");
    backup::make(server.data(), &file, server.clock.now()).unwrap();
    for (name, from) in [("live", None), ("old", Some(file.as_path()))] {
        let to = dir.path().join(name);
        let done = export::export(server.data(), from, "Shared", &to).unwrap();
        assert_eq!(done.items, put.len(), "{:?}", done.left_out);
        assert!(done.left_out.is_empty(), "{:?}", done.left_out);
        assert_eq!(read(&to), put, "{name}");
    }

    let refused = export::export(server.data(), None, "Nothing", &dir.path().join("none"));
    let said = refused.err().unwrap().to_string();
    assert!(said.contains("w-1") && said.contains("Shared"), "{said}");
    let again = export::export(server.data(), None, "w-1", &dir.path().join("live"));
    assert!(again.err().unwrap().to_string().contains("not empty"));
}

/// In a container the temporary folder is memory, or not there at all.
#[tokio::test(flavor = "multi_thread")]
async fn a_backup_is_exported_without_the_temporary_folder() {
    let server = TestServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("all.apivobackup");
    server.back_up(&file).unwrap();
    let to = dir.path().join("new/out");
    let done = command(server.data(), &["export", "Shared", "--to"])
        .arg(&to)
        .arg("--from")
        .arg(&file)
        .env("TMPDIR", dir.path().join("nowhere"))
        .output()
        .unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(to.is_dir());
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
    assert_eq!(left.len(), 2, "{left:?}");
}
