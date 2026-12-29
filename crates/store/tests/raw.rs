//! Reading and writing the text exactly as in the file, for syncing between machines.

mod support;

use std::fs;

use s1post_store::{
    Content, Doc, GLOBALS, StoreError, Workspace, content_from_yaml, content_of, merge_content,
    merge_lines,
};
use serde_json::{Value, json};
use support::{Shop, folder, request, text_of};

fn map(value: Value) -> Content {
    value.as_object().unwrap().clone()
}

fn content(shop: &Shop, id: &str) -> Content {
    shop.workspace.raw(id).unwrap().content.unwrap()
}

#[test]
fn raw_keeps_unknown_keys_and_leaves_out_secret_values() {
    let mut shop = Shop::new();
    let id = shop.add(request("Call"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    let typed = format!(
        "kind: request\nid: {id}\nname: Call\norder: 5\nurl: https://a.test\nx-group: [1, 9007199254740993]\n"
    );
    fs::write(&path, typed).unwrap();
    shop.workspace.reload().unwrap();
    let raw = shop.workspace.raw(&id).unwrap();
    assert_eq!(raw.order, 5);
    assert_eq!(raw.id.as_deref(), Some(id.as_str()));
    assert_eq!(
        Value::Object(raw.content.unwrap()),
        json!({ "kind": "request", "name": "Call", "url": "https://a.test", "x-group": [1, 9_007_199_254_740_993_u64] })
    );

    let env = shop.root_env(
        "variables:\n  - name: token\n    value: typed\n    secret: true\n  - name: vaulted\n    value: '{{vault:Khóa}}'\n    secret: true\n",
    );
    assert_eq!(
        content(&shop, &env)["variables"],
        json!([{ "name": "token", "secret": true }, { "name": "vaulted", "value": "{{vault:Khóa}}", "secret": true }])
    );
    // The other side sends a version with the values stripped: what was typed on this machine stays
    // in the file.
    let mut other = content(&shop, &env);
    other.insert("description".into(), "the team's".into());
    let path = shop.workspace.put_raw(&env, None, 7, Some(&other)).unwrap();
    let written = text_of(&path);
    assert!(written.contains("value: typed"), "{written}");
    assert!(written.contains("the team's"), "{written}");
}

impl Shop {
    /// A hand-written environment; returns its ID.
    fn root_env(&mut self, body: &str) -> String {
        let dir = self.workspace.root().join("environments");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("thu.yaml"),
            format!("kind: environment\nid: env-1\nname: Test\n{body}"),
        )
        .unwrap();
        self.workspace.reload().unwrap();
        "env-1".into()
    }
}

#[test]
fn put_raw_creates_moves_renames_and_changes_kind_without_renumbering() {
    let mut shop = Shop::new();
    let root = shop.collection().to_owned();
    let first = shop.add(request("One"));
    let order = shop.workspace.raw(&first).unwrap().order;
    let group = map(json!({ "kind": "folder", "name": "New group" }));
    shop.workspace
        .put_raw("group-1", Some(&root), order, Some(&group))
        .unwrap();
    let item = map(json!({ "kind": "request", "name": "Two", "url": "https://b.test" }));
    let path = shop
        .workspace
        .put_raw("two-1", Some("group-1"), 3, Some(&item))
        .unwrap();
    assert!(
        path.ends_with("collections/cua-hang/new-group/two.yaml"),
        "{path:?}"
    );
    assert_eq!(content(&shop, "two-1"), item);
    // Equal orders sort by ID.
    let mut wanted = [first.clone(), "group-1".to_owned()];
    wanted.sort();
    assert_eq!(shop.workspace.get(&root).unwrap().children, wanted);

    let socket = map(json!({ "kind": "websocket", "name": "Two renamed", "url": "wss://b.test" }));
    let path = shop
        .workspace
        .put_raw("two-1", Some(&root), 9, Some(&socket))
        .unwrap();
    assert!(
        path.ends_with("collections/cua-hang/two-renamed.yaml"),
        "{path:?}"
    );
    assert_eq!(content(&shop, "two-1"), socket);
    assert!(shop.workspace.get("group-1").unwrap().children.is_empty());

    // Moving a folder takes everything inside with it.
    shop.workspace
        .put_raw("two-1", Some("group-1"), 1, Some(&socket))
        .unwrap();
    let other = map(json!({ "kind": "collection", "name": "Other" }));
    shop.workspace
        .put_raw("other-1", None, 1, Some(&other))
        .unwrap();
    shop.workspace
        .put_raw("group-1", Some("other-1"), 1, Some(&group))
        .unwrap();
    let moved = shop.workspace.get("two-1").unwrap().path.clone();
    assert!(
        moved.ends_with("collections/other/new-group/two-renamed.yaml"),
        "{moved:?}"
    );
    let again = Workspace::open(shop.workspace.root()).unwrap();
    assert_eq!(
        again.get("two-1").unwrap().parent.as_deref(),
        Some("group-1")
    );

    let refused = shop.workspace.put_raw("group-1", None, 1, Some(&group));
    assert!(refused.is_err());
    let unknown = map(json!({ "kind": "mqtt", "name": "Odd" }));
    assert!(
        shop.workspace
            .put_raw("la-1", Some(&root), 1, Some(&unknown))
            .is_err()
    );
}

#[test]
fn changing_only_the_order_keeps_comments_and_a_broken_file_only_moves() {
    let mut shop = Shop::new();
    let root = shop.collection().to_owned();
    let id = shop.add(request("Note"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    let typed = format!(
        "# do not delete this line\nkind: request\nid: {id}\nname: Note\norder: 1000\nurl: https://a.test\n"
    );
    fs::write(&path, &typed).unwrap();
    shop.workspace.reload().unwrap();
    let same = content(&shop, &id);
    shop.workspace
        .put_raw(&id, Some(&root), 40, Some(&same))
        .unwrap();
    assert_eq!(text_of(&path), typed.replace("order: 1000", "order: 40"));

    let broken = format!("kind: request\nid: {id}\nurl: {{{{host}}}}/x\n  - [");
    fs::write(&path, &broken).unwrap();
    shop.workspace.reload().unwrap();
    assert_eq!(shop.workspace.raw(&id).unwrap().content, None);
    let group = map(json!({ "kind": "folder", "name": "Group" }));
    shop.workspace
        .put_raw("group-1", Some(&root), 1, Some(&group))
        .unwrap();
    let moved = shop
        .workspace
        .put_raw(&id, Some("group-1"), 2, None)
        .unwrap();
    assert_eq!(text_of(&moved), broken);
    assert!(!path.exists());
}

#[test]
fn a_file_that_vanishes_after_the_last_read_is_not_an_empty_item() {
    let mut shop = Shop::new();
    let id = shop.add(request("Call"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    fs::remove_file(&path).unwrap();
    let raw = shop.workspace.raw(&id);
    assert!(matches!(raw, Err(StoreError::Conflict { .. })), "{raw:?}");
}

#[test]
fn files_without_an_id_get_the_one_in_use() {
    let mut shop = Shop::new();
    let dir = shop.dir();
    fs::create_dir_all(dir.join("typed")).unwrap();
    fs::write(
        dir.join("typed/call.yaml"),
        "# typed\nname: Call\nurl: https://a.test\n",
    )
    .unwrap();
    let first = shop.add(request("Origin"));
    let original = shop.workspace.get(&first).unwrap().path.clone();
    fs::copy(&original, dir.join("origin 2.yaml")).unwrap();
    shop.workspace.reload().unwrap();
    let written = shop.workspace.write_missing_ids().unwrap();
    assert_eq!(written, 3, "folder, hand-written request and the copy");
    assert_eq!(shop.workspace.write_missing_ids().unwrap(), 0);
    let typed = text_of(&dir.join("typed/call.yaml"));
    assert!(typed.starts_with("# typed\n"), "{typed}");
    let again = Workspace::open(shop.workspace.root()).unwrap();
    let mut ids: Vec<String> = again.entries().map(|entry| entry.id.clone()).collect();
    ids.sort();
    let mut now: Vec<String> = shop
        .workspace
        .entries()
        .map(|entry| entry.id.clone())
        .collect();
    now.sort();
    assert_eq!(ids, now);
    for id in now.iter().filter(|id| *id != GLOBALS) {
        assert_eq!(again.raw(id).unwrap().id.as_ref(), Some(id));
    }
}

#[test]
fn content_of_is_what_the_file_will_say() {
    let mut shop = Shop::new();
    let doc = folder("Tên \"lạ\": yes 🚀");
    let id = shop.add(doc.clone());
    assert_eq!(content_of(&doc).unwrap(), content(&shop, &id));
}

#[test]
fn two_lines_of_one_script_changed_by_two_sides_are_joined() {
    let doc = |script: &str| -> Doc {
        serde_json::from_value(
            json!({ "kind": "request", "name": "A", "scripts": { "beforeRequest": script } }),
        )
        .unwrap()
    };
    let merged = merge_lines(&doc("a\nb\nc\n"), &doc("A\nb\nc\n"), &doc("a\nb\nC\n")).unwrap();
    assert!(merged.conflicts.is_empty(), "{:?}", merged.conflicts);
    assert_eq!(merged.doc, doc("A\nb\nC\n"));
    let merged = merge_lines(&doc("a\nb\n"), &doc("x\nb\n"), &doc("y\nb\n")).unwrap();
    assert_eq!(merged.conflicts, ["scripts"]);
}

#[test]
fn raw_content_is_merged_without_losing_unknown_keys_inside_rows() {
    let base = map(
        json!({ "kind": "request", "name": "A", "headers": [{ "name": "X", "value": "1", "new": true }] }),
    );
    let mut mine = base.clone();
    mine.insert("url".into(), "https://a.test".into());
    let mut theirs = base.clone();
    theirs.insert(
        "headers".into(),
        json!([{ "name": "X", "value": "2", "new": true }]),
    );
    let (merged, conflicts) = merge_content(Some(&base), &mine, &theirs);
    assert!(conflicts.is_empty());
    assert_eq!(merged["headers"], theirs["headers"]);
    assert_eq!(merged["url"], "https://a.test");
    // Without a base, places written differently must be asked about.
    let other = map(json!({ "kind": "request", "name": "B" }));
    assert_eq!(merge_content(None, &base, &other).1, ["name"]);
}

#[test]
fn shared_files_never_leave_their_folders() {
    let mut shop = Shop::new();
    let root = shop.workspace.root().to_owned();
    for path in [
        "proto/../x.proto",
        "proto/api/../../x.proto",
        "/etc/x.proto",
        "collections/x.proto",
        "proto/.hidden.proto",
        "proto/x.sh",
        "proto\\x.proto",
        "proto",
        "datasets/x.yaml",
        "datasets/files",
        "datasets/files/.draft",
        "datasets/files/../../x.csv",
        "mocks/a/mock.yaml",
        "mocks/a/data/x.json",
        "mocks/_lib/x.sh",
        ".env",
        ".s1post-scan/x",
        "x/.s1post-scan",
    ] {
        assert!(!s1post_store::is_shared_path(path), "{path}");
        assert!(shop.workspace.write_shared(path, b"x").is_err(), "{path}");
    }
    let allowed = [
        ".s1post-scan",
        "datasets/files/people.csv",
        "datasets/files/sâu/ảnh.bin",
        "mocks/_lib/money.js",
        "proto/api/shop.proto",
    ];
    for path in allowed {
        assert!(s1post_store::is_shared_path(path), "{path}");
        shop.workspace.write_shared(path, b"x").unwrap();
    }
    assert_eq!(shop.workspace.shared_files().unwrap(), allowed);
    // A symlink pointing outside: not followed, and not written through.
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.proto"), "x").unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join("proto/link")).unwrap();
    assert_eq!(shop.workspace.shared_files().unwrap(), allowed);
    assert!(
        shop.workspace
            .write_shared("proto/link/new.proto", b"x")
            .is_err()
    );
    // Written with other letter case it is the same symlink on macOS and Windows, and a name to be
    // changed on Linux.
    assert!(
        shop.workspace
            .write_shared("proto/LINK/new.proto", b"x")
            .is_err()
    );
    assert!(!outside.path().join("new.proto").exists());
}

fn code_mock(shop: &mut Shop) -> String {
    let home = shop.workspace.root().join("mocks/cua-hang");
    for (path, text) in [
        (
            "mock.yaml",
            "kind: mock\nid: mock-1\nname: Cửa hàng\nanswers: code\nscenarios:\n- name: default\n  default: true\n",
        ),
        ("default.js", "// default\n"),
        ("lib/util.js", "// util\n"),
        ("data/users.json", "[]\n"),
    ] {
        let path = home.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    shop.workspace.reload().unwrap();
    "mock-1".into()
}

#[test]
fn a_mock_carries_the_files_of_its_folder() {
    let mut shop = Shop::new();
    let id = code_mock(&mut shop);
    let whole = content(&shop, &id);
    assert_eq!(
        whole["files"],
        json!({ "data/users.json": "[]\n", "default.js": "// default\n", "lib/util.js": "// util\n" })
    );

    let mut other = Shop::new();
    let order = shop.workspace.raw(&id).unwrap().order;
    let yaml = other
        .workspace
        .put_raw(&id, None, order, Some(&whole))
        .unwrap();
    assert_eq!(content(&other, &id), whole);
    let home = yaml.parent().unwrap().to_owned();
    assert_eq!(text_of(&home.join("lib/util.js")), "// util\n");
    assert!(!text_of(&yaml).contains("// util"), "{}", text_of(&yaml));

    // Change one file, remove one file.
    let mut next = whole.clone();
    next["files"] = json!({ "data/users.json": "[]\n", "default.js": "// new\n" });
    other
        .workspace
        .put_raw(&id, None, order, Some(&next))
        .unwrap();
    assert_eq!(text_of(&home.join("default.js")), "// new\n");
    assert!(!home.join("lib/util.js").exists());
    assert_eq!(content(&other, &id), next);

    // A move alone touches no file.
    other.workspace.put_raw(&id, None, order + 1, None).unwrap();
    assert_eq!(text_of(&home.join("default.js")), "// new\n");
}

#[test]
fn files_of_a_mock_never_leave_its_folder() {
    let mut shop = Shop::new();
    let id = code_mock(&mut shop);
    let whole = content(&shop, &id);
    let outside = tempfile::tempdir().unwrap();
    for name in [
        "../x.js",
        "/etc/x.js",
        "mock.yaml",
        ".an.js",
        "lib/x.sh",
        "a\\b.js",
    ] {
        let mut bad = whole.clone();
        bad["files"] = json!({ name: "x" });
        assert!(
            shop.workspace.put_raw(&id, None, 1, Some(&bad)).is_err(),
            "{name}"
        );
    }
    let home = shop.workspace.root().join("mocks/cua-hang");
    std::os::unix::fs::symlink(outside.path(), home.join("link")).unwrap();
    let mut bad = whole.clone();
    bad["files"] = json!({ "link/x.js": "x" });
    assert!(shop.workspace.put_raw(&id, None, 1, Some(&bad)).is_err());
    assert!(!outside.path().join("x.js").exists());
    assert_eq!(content(&shop, &id), whole);
}

#[test]
fn a_mistake_in_a_hand_merged_text_is_named_once_with_its_own_line() {
    let told = |text: &str| content_from_yaml("grpc", text).unwrap_err().to_string();
    let message = told("name: a\naddress http://x\nmethod: A\n");
    assert!(message.contains("a colon is missing"), "{message}");
    assert_eq!(message.matches("line ").count(), 1, "{message}");
    // The key above it stands on line 1 of the text, not below a kind the user never sees.
    let message = told("name: a\nmessages: 5\n");
    assert!(message.contains("line 2"), "{message}");
}
