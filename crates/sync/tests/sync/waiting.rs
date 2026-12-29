//! What a machine cannot place yet waits there. Nothing else may be lost or stopped by it. One
//! machine is a real folder, because only there does removing a folder take what is inside along.

use std::{fs, path::PathBuf};

use s1post_store::Content;
use s1post_sync::file_id;
use serde_json::{Value, json};

use crate::{
    files::Files,
    mem::{Mem, User, canonical},
    server::Server,
    sim::{Client, Net},
};

const SHOP: &str = "c-1";
const SHELF: &str = "f-1";
const BOOK: &str = "r-1";

struct Team {
    server: Server,
    an: Client<Mem>,
    binh: Client<Files>,
    root: PathBuf,
    _dir: tempfile::TempDir,
}

fn sync<U: User>(client: &mut Client<U>, server: &mut Server) {
    for _ in 0..60 {
        client.step(server, Net::Fine).expect("syncing failed");
        if client.quiet {
            return;
        }
    }
    panic!("{} never settled", client.name);
}

fn raw(value: Value) -> Content {
    value.as_object().unwrap().clone()
}

fn group(kind: &str, name: &str) -> Content {
    canonical(json!({ "kind": kind, "name": name }))
}

impl Team {
    /// A collection with a folder holding one request, in step on both machines.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut team = Self {
            server: Server::new(),
            an: Client::new("an", Mem::new(), 500, 500),
            binh: Client::new("binh", Files::new(dir.path()), 500, 500),
            root: dir.path().join("ws"),
            _dir: dir,
        };
        let book = canonical(json!({ "kind": "request", "name": "B", "url": "https://a.test" }));
        (team.an.disk).create(SHOP, None, 0, &group("collection", "Shop"));
        (team.an.disk).create(SHELF, Some(SHOP), 0, &group("folder", "Shelf"));
        team.an.disk.create(BOOK, Some(SHELF), 0, &book);
        team.both();
        team
    }

    fn both(&mut self) {
        sync(&mut self.an, &mut self.server);
        sync(&mut self.binh, &mut self.server);
    }

    fn add_file(&mut self, path: &str) {
        let content = raw(json!({ "kind": "file", "name": path, "text": "x" }));
        self.an.disk.create(&file_id(path), None, 0, &content);
    }

    fn has(&self, id: &str) -> bool {
        self.server.all().iter().any(|r| r.id == id && !r.deleted)
    }

    fn held(&self) -> usize {
        self.binh.engine.state().held.len()
    }
}

/// Adds a group of a kind only newer apps know.
fn add_drawer(team: &mut Team, parent: Option<&str>) {
    let drawer = raw(json!({ "kind": "drawer", "name": "Drawer" }));
    team.an.disk.create("d-1", parent, 9, &drawer);
}

/// The request inside is news to nobody, so losing it here would delete it for everyone once the
/// folder can be placed again.
#[test]
fn a_folder_moved_where_this_app_cannot_follow_stays_with_all_inside() {
    let mut team = Team::new();
    add_drawer(&mut team, Some(SHOP));
    (team.an.disk).create("f-2", Some("d-1"), 0, &group("folder", "Inner"));
    team.an.disk.relocate(SHELF, Some("f-2"), 0);
    let mut edited = team.binh.disk.tree()[BOOK].content.clone();
    edited.insert("url".into(), "https://binh.test".into());
    team.binh.disk.edit(BOOK, &edited);
    team.both();
    let tree = team.binh.disk.tree();
    assert!(tree.contains_key(SHELF));
    assert_eq!(tree[BOOK].content["url"], "https://binh.test");

    team.an.disk.relocate(SHELF, Some(SHOP), 0);
    team.both();
    team.both();
    assert!(team.has(BOOK));
    assert_eq!(
        team.an.disk.tree()[BOOK].content["url"],
        "https://binh.test"
    );
}

#[test]
fn a_folder_waiting_while_its_collection_is_deleted_keeps_all_inside() {
    let mut team = Team::new();
    (team.an.disk).create("c-2", None, 1, &group("collection", "Other"));
    add_drawer(&mut team, None);
    team.an.disk.relocate(SHELF, Some("d-1"), 0);
    sync(&mut team.an, &mut team.server);
    team.an.disk.remove(SHOP);
    team.both();
    assert!(team.binh.disk.tree().contains_key(BOOK));

    team.an.disk.relocate(SHELF, Some("c-2"), 0);
    team.both();
    team.both();
    let tree = team.binh.disk.tree();
    assert_eq!(tree[SHELF].place.parent.as_deref(), Some("c-2"));
    assert!(tree.contains_key(BOOK) && team.has(BOOK));
    assert!(!tree.contains_key(SHOP) && !team.has(SHOP));
    assert_eq!(team.held(), 1);
}

#[test]
fn a_file_that_becomes_a_folder_and_back_arrives() {
    let mut team = Team::new();
    let (file, inside) = ("proto/a.proto", "proto/a.proto/b.proto");
    team.add_file(file);
    team.both();
    for (old, new) in [(file, inside), (inside, file)] {
        team.an.disk.remove(&file_id(old));
        team.add_file(new);
        team.both();
        assert_eq!(fs::read_to_string(team.root.join(new)).unwrap(), "x");
        assert_eq!(team.held(), 0);
        assert!(team.has(&file_id(new)) && !team.has(&file_id(old)));
    }
}

/// Both files wait until the user clears the way, and nothing is written behind the link.
#[cfg(unix)]
#[test]
fn a_file_behind_something_of_the_users_own_waits_and_the_rest_arrives() {
    let mut team = Team::new();
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(team.root.join("proto/own.proto")).unwrap();
    fs::write(team.root.join("proto/own.proto/note.txt"), "mine").unwrap();
    std::os::unix::fs::symlink(outside.path(), team.root.join("proto/link")).unwrap();
    team.add_file("proto/link/a.proto");
    team.add_file("proto/own.proto");
    team.add_file("proto/good.proto");
    team.both();
    assert!(team.root.join("proto/good.proto").exists());
    assert_eq!(team.held(), 2);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    assert!(team.root.join("proto/own.proto/note.txt").exists());

    fs::remove_file(team.root.join("proto/link")).unwrap();
    team.both();
    assert!(team.root.join("proto/link/a.proto").exists());
    assert_eq!(team.held(), 1);
}

#[test]
fn a_workspace_name_that_cannot_be_read_waits_and_the_rest_arrives() {
    let mut team = Team::new();
    let content = raw(json!({ "kind": "workspace", "name": 5 }));
    team.an.disk.edit(s1post_sync::MANIFEST, &content);
    (team.an.disk).create("c-2", None, 1, &group("collection", "Other"));
    team.both();
    assert!(team.binh.disk.tree().contains_key("c-2"));
    assert_eq!(team.held(), 1);
}
