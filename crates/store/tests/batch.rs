//! Writing several items as one operation.

mod support;

use s1post_store::{Doc, GLOBALS, Save, StoreError, Workspace};
use support::{Shop, folder, request};

fn save(workspace: &Workspace, id: &str, name: &str) -> Save {
    let mut doc: Doc = workspace.get(id).unwrap().doc.as_ref().clone();
    doc.set_name(name);
    Save {
        id: id.into(),
        doc,
        expected: Some(workspace.get(id).unwrap().revision.clone()),
    }
}

/// Every file and its content.
fn snapshot(workspace: &Workspace) -> Vec<(String, String)> {
    let mut files = vec![];
    let mut waiting = vec![workspace.root().to_owned()];
    while let Some(dir) = waiting.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                files.push((path.display().to_string(), support::text_of(&path)));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn a_parent_and_its_children_change_together() {
    let mut shop = Shop::new();
    let root = shop.collection().to_owned();
    let outer = shop.add(folder("Old"));
    let place = shop.at(&outer, 0);
    let inner = shop.workspace.add(request("Old send"), &place).unwrap();
    let saves = vec![
        save(&shop.workspace, &root, "New shop"),
        save(&shop.workspace, &outer, "New"),
        save(&shop.workspace, &inner, "New send"),
        save(&shop.workspace, GLOBALS, "globals"),
    ];
    let revisions = shop.workspace.save_all(saves).unwrap();
    assert_eq!(revisions.len(), 4);
    let entry = shop.workspace.get(&inner).unwrap();
    assert_eq!(entry.doc.name(), "New send");
    assert_eq!(entry.revision, revisions[2]);
    assert!(
        entry
            .path
            .ends_with("collections/new-shop/new/new-send.yaml"),
        "{}",
        entry.path.display()
    );
    let reopened = Workspace::open(shop.workspace.root()).unwrap();
    assert_eq!(reopened.get(&outer).unwrap().doc.name(), "New");
}

#[test]
fn one_stale_item_keeps_every_file_as_it_was() {
    let mut shop = Shop::new();
    let first = shop.add(request("A"));
    let second = shop.add(request("B"));
    let saves = vec![
        save(&shop.workspace, &first, "A2"),
        save(&shop.workspace, &second, "B2"),
    ];
    let path = shop.workspace.get(&second).unwrap().path.clone();
    let text = support::text_of(&path).replace("name: B", "name: Other");
    std::fs::write(&path, text).unwrap();
    let before = snapshot(&shop.workspace);
    let error = shop.workspace.save_all(saves).unwrap_err();
    assert!(matches!(error, StoreError::Conflict { id } if id == second));
    assert_eq!(snapshot(&shop.workspace), before);
}

#[cfg(unix)]
#[test]
fn a_failure_half_way_puts_everything_back() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let mut shop = Shop::new();
    let root = shop.collection().to_owned();
    let id = shop.add(request("A"));
    let before = snapshot(&shop.workspace);
    let saves = vec![
        save(&shop.workspace, &id, "Another name"),
        save(&shop.workspace, &root, "Another shop"),
    ];
    // The files inside can be written but the collection's folder cannot be renamed.
    let collections = shop.workspace.root().join("collections");
    fs::set_permissions(&collections, fs::Permissions::from_mode(0o555)).unwrap();
    let result = shop.workspace.save_all(saves);
    fs::set_permissions(&collections, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(result, Err(StoreError::Io { .. })));
    assert_eq!(snapshot(&shop.workspace), before);
    assert_eq!(shop.workspace.get(&id).unwrap().doc.name(), "A");
}
