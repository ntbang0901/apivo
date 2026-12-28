//! Adding, editing, moving, deleting, and conflicts with someone editing the files from outside.

mod support;

use s1post_store::{
    CollectionDoc, Doc, EnvironmentDoc, ExampleDoc, GLOBALS, Place, RequestDoc, StoreError, Tree,
    VariableDoc, Workspace,
};
use support::{Shop, collection, folder, request, text_of};

#[test]
fn new_items_go_where_the_user_put_them() {
    let mut shop = Shop::new();
    let root = shop.collection().to_owned();
    for name in ["A", "B", "C"] {
        shop.add(request(name));
    }
    let place = shop.at(&root, 1);
    shop.workspace.add(request("middle"), &place).unwrap();
    let place = shop.at(&root, 0);
    shop.workspace.add(folder("first"), &place).unwrap();
    assert_eq!(shop.top(), ["first", "A", "middle", "B", "C"]);
    let reopened = Workspace::open(shop.workspace.root()).unwrap();
    let ids = &reopened.get(&root).unwrap().children;
    assert_eq!(ids, &shop.workspace.get(&root).unwrap().children);
}

#[test]
fn order_never_runs_out_of_room() {
    let mut shop = Shop::new();
    let root = shop.collection().to_owned();
    shop.add(request("first"));
    shop.add(request("last"));
    // Always inserts right after the first item, so the gap there shrinks until it runs out.
    let mut expected = vec!["first".to_owned(), "last".to_owned()];
    for number in 0..40 {
        let name = format!("insert {number}");
        let place = shop.at(&root, 1);
        shop.workspace.add(request(&name), &place).unwrap();
        expected.insert(1, name);
        assert_eq!(shop.top(), expected);
    }
}

#[test]
fn moving_keeps_ids_and_follows_the_drop_position() {
    let mut shop = Shop::new();
    let root = shop.collection().to_owned();
    let ids: Vec<String> = ["A", "B", "C", "D"]
        .iter()
        .map(|name| shop.add(request(name)))
        .collect();
    // Dropping A between C and D: the position counts on the list before the move.
    let place = shop.at(&root, 3);
    shop.workspace.relocate(&[ids[0].clone()], &place).unwrap();
    assert_eq!(shop.top(), ["B", "C", "A", "D"]);
    let place = shop.at(&root, 0);
    shop.workspace
        .relocate(&[ids[3].clone(), ids[0].clone()], &place)
        .unwrap();
    assert_eq!(shop.top(), ["D", "A", "B", "C"]);

    let inner = shop.add(folder("Inner"));
    let place = shop.inside(&inner);
    shop.workspace
        .relocate(&[ids[1].clone(), ids[2].clone()], &place)
        .unwrap();
    assert_eq!(shop.names(&inner), ["B", "C"]);
    assert_eq!(shop.top(), ["D", "A", "Inner"]);
    assert!(shop.dir().join("inner/b.yaml").is_file());
    assert_eq!(shop.request(&ids[1]).name, "B");
}

#[test]
fn a_folder_cannot_move_into_itself() {
    let mut shop = Shop::new();
    let outer = shop.add(folder("Outer"));
    let place = shop.inside(&outer);
    let inner = shop.workspace.add(folder("Inner"), &place).unwrap();
    for target in [&outer, &inner] {
        let place = shop.inside(target);
        let refused = shop
            .workspace
            .relocate(std::slice::from_ref(&outer), &place);
        assert!(matches!(refused, Err(StoreError::Refused(_))));
    }
    assert_eq!(shop.names(&outer), ["Inner"]);
}

#[test]
fn items_only_go_where_they_make_sense() {
    let mut shop = Shop::new();
    let loose = shop.workspace.add(request("stray"), &Place::default());
    assert!(matches!(loose, Err(StoreError::Refused(_))));
    let place = shop.root();
    let nested = shop.workspace.add(collection("nested"), &place);
    assert!(matches!(nested, Err(StoreError::Refused(_))));
}

#[test]
fn renaming_renames_the_file_but_not_the_id() {
    let mut shop = Shop::new();
    let id = shop.add(request("Old name"));
    let revision = shop.workspace.get(&id).unwrap().revision.clone();
    let new = shop
        .workspace
        .save(&id, request("New name"), Some(&revision))
        .unwrap();
    assert_ne!(new, revision);
    assert!(shop.dir().join("new-name.yaml").is_file());
    assert!(!shop.dir().join("old-name.yaml").exists());
    assert_eq!(shop.request(&id).name, "New name");

    let group = shop.add(folder("Group"));
    let place = shop.inside(&group);
    let inside = shop.workspace.add(request("Inside"), &place).unwrap();
    shop.workspace.save(&group, folder("Squad"), None).unwrap();
    assert!(shop.dir().join("squad/inside.yaml").is_file());
    assert_eq!(shop.request(&inside).name, "Inside");
}

#[test]
fn items_with_the_same_name_get_separate_files() {
    let mut shop = Shop::new();
    shop.add(request("Đăng nhập"));
    shop.add(request("Dang nhap"));
    shop.add(folder("ĐĂNG NHẬP"));
    assert_eq!(shop.top().len(), 3);
    assert!(shop.dir().join("dang-nhap.yaml").is_file());
    assert!(shop.dir().join("dang-nhap-2.yaml").is_file());
    assert!(shop.dir().join("dang-nhap-3/folder.yaml").is_file());
}

#[test]
fn outside_edits_are_never_overwritten() {
    let mut shop = Shop::new();
    let id = shop.add(request("Shared"));
    let seen = shop.workspace.get(&id).unwrap().clone();
    let theirs = text_of(&seen.path).replace("https://a.test", "https://someone-else.test");
    std::fs::write(&seen.path, &theirs).unwrap();

    let refused = shop
        .workspace
        .save(&id, request("Mine"), Some(&seen.revision));
    assert!(matches!(refused, Err(StoreError::Conflict { .. })));
    assert_eq!(text_of(&seen.path), theirs);

    let change = shop.workspace.reload().unwrap();
    assert_eq!(change.changed, std::slice::from_ref(&id));
    assert_eq!(shop.request(&id).url, "https://someone-else.test");
    let still = shop
        .workspace
        .save(&id, request("Mine"), Some(&seen.revision));
    assert!(matches!(still, Err(StoreError::Conflict { .. })));
    let now = shop.workspace.get(&id).unwrap().revision.clone();
    shop.workspace
        .save(&id, request("Mine"), Some(&now))
        .unwrap();
}

#[test]
fn changes_made_by_the_app_and_by_others_are_both_reported_once() {
    let mut shop = Shop::new();
    shop.workspace.take_change();
    let id = shop.add(request("New"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    std::fs::write(&path, text_of(&path) + "tags: [a]\n").unwrap();
    shop.workspace.reload().unwrap();
    let change = shop.workspace.take_change();
    assert_eq!(change.added, std::slice::from_ref(&id));
    assert_eq!(change.changed, std::slice::from_ref(&id));
    assert!(change.moved);
    shop.workspace.reload().unwrap();
    assert!(shop.workspace.take_change().is_empty());
}

#[test]
fn an_item_replaced_under_the_same_id_is_changed_rather_than_gone() {
    let mut shop = Shop::new();
    let group = shop.add(folder("Group"));
    let place = shop.inside(&group);
    let old = shop.workspace.add(request("Old"), &place).unwrap();
    shop.workspace.take_change();
    let tree = Tree {
        id: group.clone(),
        ..Tree::leaf(folder("New group"))
    };
    let removed = shop.workspace.remove(&group, &shop.trash()).unwrap();
    shop.workspace.insert(&tree, &removed.place).unwrap();
    let passing = shop.add(request("Added then deleted"));
    shop.workspace.remove(&passing, &shop.trash()).unwrap();
    let change = shop.workspace.take_change();
    assert_eq!(change.changed, [group]);
    assert_eq!(change.removed, [old]);
    assert!(change.added.is_empty());
    assert!(change.moved);
}

#[test]
fn saving_the_same_content_does_not_touch_the_file() {
    let mut shop = Shop::new();
    let id = shop.add(request("Still"));
    let entry = shop.workspace.get(&id).unwrap().clone();
    let before = std::fs::metadata(&entry.path).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let doc = entry.doc.as_ref().clone();
    let revision = shop
        .workspace
        .save(&id, doc, Some(&entry.revision))
        .unwrap();
    assert_eq!(revision, entry.revision);
    let after = std::fs::metadata(&entry.path).unwrap().modified().unwrap();
    assert_eq!(before, after);
}

#[test]
fn removed_items_come_back_whole() {
    let mut shop = Shop::new();
    shop.add(request("Before"));
    let group = shop.add(folder("Group"));
    shop.add(request("After"));
    let place = shop.inside(&group);
    let inside = shop.workspace.add(request("Inside"), &place).unwrap();
    std::fs::write(shop.dir().join("group/notes.txt"), "private file").unwrap();

    let trash = shop.trash();
    let removed = shop.workspace.remove(&group, &trash).unwrap();
    assert_eq!(shop.top(), ["Before", "After"]);
    assert!(shop.workspace.get(&inside).is_err());
    assert!(removed.path.starts_with(&trash));

    let place = removed.place.clone();
    let id = shop.workspace.restore(&removed, &place).unwrap();
    assert_eq!(id, group);
    assert_eq!(shop.top(), ["Before", "Group", "After"]);
    assert_eq!(shop.request(&inside).name, "Inside");
    assert_eq!(text_of(&shop.dir().join("group/notes.txt")), "private file");
}

#[test]
fn a_broken_corner_of_the_workspace_does_not_stop_work_elsewhere() {
    let mut shop = Shop::new();
    let id = shop.add(request("Still here"));
    // A regular file where the environments folder should be makes the whole workspace unreadable
    // again.
    let blocked = shop.workspace.root().join("environments");
    std::fs::remove_dir_all(&blocked).ok();
    std::fs::write(&blocked, "").unwrap();
    assert!(shop.workspace.reload().is_err());
    let removed = shop.workspace.remove(&id, &shop.trash()).unwrap();
    assert!(shop.top().is_empty());
    let back = shop.workspace.restore(&removed, &removed.place).unwrap();
    assert_eq!(back, id);
    shop.add(request("New"));
    assert_eq!(shop.top(), ["Still here", "New"]);
}

#[test]
fn the_tree_in_memory_is_what_a_fresh_reading_gives() {
    let mut shop = Shop::new();
    let group = shop.add(folder("Group"));
    let place = shop.inside(&group);
    for name in ["Two", "One", "Two"] {
        shop.workspace.add(request(name), &place).unwrap();
    }
    let removed = shop.workspace.remove(&group, &shop.trash()).unwrap();
    shop.add(request("Squeezed in"));
    shop.workspace.restore(&removed, &removed.place).unwrap();
    let place = Place {
        index: Some(1),
        ..shop.inside(&group)
    };
    for number in 0..15 {
        let doc = request(&format!("Insert {number}"));
        shop.workspace.add(doc, &place).unwrap();
    }
    let environment = Doc::Environment(EnvironmentDoc {
        name: "Test".into(),
        ..EnvironmentDoc::default()
    });
    shop.workspace.add(environment, &Place::default()).unwrap();
    shop.workspace.take_change();
    let again = shop.workspace.reload().unwrap();
    assert!(again.is_empty(), "{again:?}");
}

#[test]
fn an_item_restored_beside_its_copy_becomes_its_own_item() {
    let mut shop = Shop::new();
    let id = shop.add(request("Origin"));
    let removed = shop.workspace.remove(&id, &shop.trash()).unwrap();
    let tree = Tree {
        id: id.clone(),
        ..Tree::leaf(request("Imported again"))
    };
    shop.workspace.insert(&tree, &removed.place).unwrap();
    let back = shop.workspace.restore(&removed, &removed.place).unwrap();
    assert_eq!(shop.request(&back).name, "Origin");
    assert_eq!(shop.top().len(), 2);
    assert!(shop.workspace.reload().unwrap().is_empty());
}

#[test]
fn duplicates_stand_next_to_the_original_with_new_ids() {
    let mut shop = Shop::new();
    let group = shop.add(folder("Group"));
    let place = shop.inside(&group);
    shop.workspace.add(request("One"), &place).unwrap();
    shop.add(request("Last"));
    let copy = shop.workspace.duplicate(&group, "Group (copy)").unwrap();
    assert_eq!(shop.top(), ["Group", "Group (copy)", "Last"]);
    assert_eq!(shop.names(&copy), ["One"]);
    let ids = |id: &str| shop.workspace.get(id).unwrap().children.clone();
    assert_ne!(ids(&copy), ids(&group));
}

fn with_examples(ids: &[&str]) -> Doc {
    let example = |id: &&str| ExampleDoc {
        id: (*id).into(),
        ..ExampleDoc::default()
    };
    Doc::Request(Box::new(RequestDoc {
        name: "Xem".into(),
        examples: ids.iter().map(example).collect(),
        ..RequestDoc::default()
    }))
}

fn example_ids(workspace: &Workspace, id: &str) -> Vec<String> {
    let Doc::Request(doc) = workspace.get(id).unwrap().doc.as_ref().clone() else {
        panic!("not a request");
    };
    doc.examples.into_iter().map(|one| one.id).collect()
}

#[test]
fn a_copy_gets_its_own_examples() {
    let mut shop = Shop::new();
    let id = shop.add(with_examples(&["a", "b"]));
    let copy = shop.workspace.duplicate(&id, "View (copy)").unwrap();
    assert_eq!(example_ids(&shop.workspace, &id), ["a", "b"]);
    let copied = example_ids(&shop.workspace, &copy);
    assert_eq!(copied.len(), 2);
    assert!(!copied.contains(&"a".into()) && copied[0] != copied[1]);
}

#[test]
fn examples_in_a_file_copied_by_hand_are_not_those_of_the_original() {
    let mut shop = Shop::new();
    let id = shop.add(with_examples(&["a", "b"]));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    std::fs::copy(&path, shop.dir().join("z-copy.yaml")).unwrap();
    let copy = shop.workspace.reload().unwrap().added[0].clone();
    assert_eq!(example_ids(&shop.workspace, &id), ["a", "b"]);
    let copied = example_ids(&shop.workspace, &copy);
    assert!(copied.iter().all(|id| id != "a" && id != "b") && copied[0] != copied[1]);
    // Reopening the app, or adding another request, leaves the IDs the same.
    shop.add(with_examples(&["c"]));
    let reopened = Workspace::open(shop.workspace.root()).unwrap();
    for workspace in [&shop.workspace, &reopened] {
        assert_eq!(example_ids(workspace, &id), ["a", "b"]);
        assert_eq!(example_ids(workspace, &copy), copied);
    }
}

#[test]
fn examples_written_by_hand_without_ids_can_be_told_apart() {
    let mut shop = Shop::new();
    let id = shop.add(with_examples(&["", "a", "", "a"]));
    let ids = example_ids(&shop.workspace, &id);
    let distinct: std::collections::HashSet<&String> = ids.iter().collect();
    assert_eq!(distinct.len(), 4, "{ids:?}");
    assert!(ids[1] == "a" && ids.iter().all(|id| !id.is_empty()));
    let reopened = Workspace::open(shop.workspace.root()).unwrap();
    assert_eq!(example_ids(&reopened, &id), ids);
}

#[test]
fn a_file_left_half_merged_is_still_the_same_item() {
    let mut shop = Shop::new();
    let id = shop.add(request("Xem"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    let whole = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("<<<<<<< HEAD\n{whole}=======\n")).unwrap();
    let change = shop.workspace.reload().unwrap();
    assert!(change.removed.is_empty() && change.added.is_empty());
    assert!(shop.workspace.get(&id).unwrap().problem.is_some());
    std::fs::write(&path, whole).unwrap();
    shop.workspace.reload().unwrap();
    assert!(shop.workspace.get(&id).unwrap().problem.is_none());
}

#[test]
fn a_file_copied_by_hand_becomes_its_own_item() {
    let mut shop = Shop::new();
    let id = shop.add(request("Origin"));
    let path = shop.workspace.get(&id).unwrap().path.clone();
    std::fs::copy(&path, shop.dir().join("z-copy.yaml")).unwrap();
    let change = shop.workspace.reload().unwrap();
    assert_eq!(change.added.len(), 1);
    assert_eq!(shop.top(), ["Origin", "Origin"]);
    let twin = change.added[0].clone();
    shop.workspace.save(&twin, request("Copy"), None).unwrap();
    assert_eq!(shop.request(&id).name, "Origin");
    assert_eq!(shop.request(&twin).name, "Copy");
}

#[test]
fn folders_made_in_finder_are_folders() {
    let mut shop = Shop::new();
    let dir = shop.dir().join("hand made");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("a.yaml"), "name: A\nurl: https://a.test\n").unwrap();
    std::fs::write(dir.join(".an.yaml"), "name: Hidden\n").unwrap();
    std::fs::write(dir.join("doc.md"), "# not a request").unwrap();
    shop.workspace.reload().unwrap();
    let id = shop.child("hand made");
    assert_eq!(shop.names(&id), ["A"]);
    shop.workspace.save(&id, folder("Self made"), None).unwrap();
    assert_eq!(shop.names(&id), ["A"]);
    assert_eq!(shop.workspace.get(&id).unwrap().doc.name(), "Self made");
}

#[test]
fn globals_exist_before_their_file_does() {
    let mut shop = Shop::new();
    assert_eq!(shop.workspace.environments().len(), 0);
    let entry = shop.workspace.get(GLOBALS).unwrap().clone();
    let doc = Doc::Environment(EnvironmentDoc {
        name: "Globals".into(),
        variables: vec![VariableDoc::new("ten", "x")],
        ..EnvironmentDoc::default()
    });
    shop.workspace
        .save(GLOBALS, doc.clone(), Some(&entry.revision))
        .unwrap();
    assert!(shop.workspace.root().join("globals.yaml").is_file());
    assert_eq!(*shop.workspace.get(GLOBALS).unwrap().doc, doc);
    let trash = shop.trash();
    assert!(shop.workspace.remove(GLOBALS, &trash).is_err());
}

#[test]
fn an_existing_folder_with_other_files_can_become_a_workspace() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("README.md"), "existing code").unwrap();
    assert!(!Workspace::is_workspace(dir.path()));
    Workspace::create(dir.path(), "Repo").unwrap();
    assert!(Workspace::is_workspace(dir.path()));
    assert!(Workspace::create(dir.path(), "Second time").is_err());
}

#[test]
fn the_manifest_follows_edits_made_outside() {
    let mut shop = Shop::new();
    let path = shop.workspace.root().join("s1post.yaml");
    assert!(!shop.workspace.reload_manifest().unwrap());
    let text = text_of(&path).replace("Dự án", "Dự án mới 🚀") + "note: mine\n";
    std::fs::write(&path, text).unwrap();
    assert!(shop.workspace.reload_manifest().unwrap());
    let manifest = shop.workspace.manifest().clone();
    assert_eq!(manifest.name, "Dự án mới 🚀");
    shop.workspace.set_manifest(manifest).unwrap();
    assert!(text_of(&path).contains("mine"));
}

#[test]
fn only_files_made_by_the_app_count_as_its_own() {
    let shop = Shop::new();
    let root = shop.workspace.root();
    std::fs::write(root.join("main.rs"), "").unwrap();
    let own = Workspace::own_paths(root);
    assert_eq!(own, [root.join("s1post.yaml"), root.join("collections")]);
}

#[test]
fn copies_made_together_point_at_each_other() {
    let environment = |extends: Option<&Tree>| {
        Tree::leaf(Doc::Environment(EnvironmentDoc {
            extends: extends.map(|base| base.id.clone()),
            ..EnvironmentDoc::default()
        }))
    };
    let base = environment(None);
    let real = environment(Some(&base));
    let shop = Tree::leaf(Doc::Collection(CollectionDoc {
        environments: vec![real.id.clone(), "elsewhere".into()],
        ..CollectionDoc::default()
    }));
    let copies = Tree::with_new_ids(&[real, base, shop]);
    let Doc::Environment(real) = copies[0].doc.as_ref() else {
        panic!("not an environment")
    };
    assert_eq!(real.extends.as_ref(), Some(&copies[1].id));
    let Doc::Collection(shop) = copies[2].doc.as_ref() else {
        panic!("not a collection")
    };
    let expected = [copies[0].id.clone(), "elsewhere".into()];
    assert_eq!(shop.environments, expected);
}

#[test]
fn a_copied_collection_logs_in_with_its_own_copy_of_the_login_request() {
    let login = Tree::leaf(request("Sign in"));
    let auth = |id: &str| {
        let auth = serde_json::json!({ "type": "loginRequest", "request": id });
        Some(serde_json::from_value(auth).unwrap())
    };
    let shop = Tree {
        children: vec![login.clone()],
        ..Tree::leaf(Doc::Collection(CollectionDoc {
            auth: auth(&login.id),
            ..CollectionDoc::default()
        }))
    };
    let other = Tree::leaf(Doc::Collection(CollectionDoc {
        auth: auth("elsewhere"),
        ..CollectionDoc::default()
    }));
    let copies = Tree::with_new_ids(&[shop, other]);
    let target = |tree: &Tree| match tree.doc.as_ref() {
        Doc::Collection(doc) => doc.auth.clone().unwrap().params["request"].clone(),
        _ => panic!("not a collection"),
    };
    assert_ne!(copies[0].children[0].id, login.id);
    assert_eq!(target(&copies[0]), copies[0].children[0].id);
    assert_eq!(target(&copies[1]), "elsewhere");
}

#[test]
fn many_items_added_at_once_stand_together_or_not_at_all() {
    let mut shop = Shop::new();
    shop.add(request("first"));
    shop.add(request("last"));
    let root = shop.collection().to_owned();
    let place = shop.at(&root, 1);
    let trees = ["A", "A", "B"].map(|name| s1post_store::Tree::leaf(request(name)));
    let ids = shop.workspace.insert_all(&trees, &place).unwrap();
    assert_eq!(ids.len(), 3);
    assert_eq!(shop.top(), ["first", "A", "A", "B", "last"]);
    assert!(shop.dir().join("a-2.yaml").is_file());

    let mixed = [request("C"), collection("misplaced")].map(s1post_store::Tree::leaf);
    let refused = shop.workspace.insert_all(&mixed, &shop.root());
    assert!(matches!(refused, Err(StoreError::Refused(_))));
    assert_eq!(shop.top().len(), 5);
}

#[test]
fn a_move_that_fails_halfway_leaves_everything_in_place() {
    let mut shop = Shop::new();
    let ids = ["A", "B", "C"].map(|name| shop.add(request(name)));
    let group = shop.add(folder("Group"));
    std::fs::remove_file(&shop.workspace.get(&ids[1]).unwrap().path).unwrap();
    let place = shop.inside(&group);
    shop.workspace.relocate(&ids, &place).unwrap_err();
    assert_eq!(shop.top(), ["A", "C", "Group"]);
    assert!(shop.names(&group).is_empty());
}

#[test]
fn the_tree_after_removals_matches_the_files() {
    let mut shop = Shop::new();
    let group = shop.add(folder("Group"));
    let place = shop.inside(&group);
    let inside = shop.workspace.add(request("Inner"), &place).unwrap();
    let ids = ["A", "B"].map(|name| shop.add(request(name)));
    shop.workspace.take_change();
    let trash = shop.trash();
    let first = shop.workspace.remove(&ids[0], &trash).unwrap();
    let second = shop.workspace.remove(&group, &trash).unwrap();
    let mut gone = vec![ids[0].clone(), group.clone(), inside];
    gone.sort();
    let mut change = shop.workspace.take_change();
    change.removed.sort();
    assert_eq!(change.removed, gone);
    assert!(change.moved);
    assert!(shop.workspace.reload().unwrap().is_empty());
    assert_eq!(shop.top(), ["B"]);

    for removed in [&second, &first] {
        let place = removed.place.clone();
        shop.workspace.restore(removed, &place).unwrap();
    }
    assert_eq!(shop.top(), ["Group", "A", "B"]);
    assert_eq!(shop.names(&group), ["Inner"]);
    let mut change = shop.workspace.take_change();
    change.added.sort();
    assert_eq!(change.added, gone);
    assert!(shop.workspace.reload().unwrap().is_empty());
}

/// An item's file name may differ from its name: duplicates, or a name Windows does not allow.
#[test]
fn renaming_an_item_does_not_count_its_own_file_as_taken() {
    let mut shop = Shop::new();
    let device = shop.add(folder("Con"));
    let first = shop.add(request("Order"));
    let second = shop.add(request("Order"));
    assert!(shop.dir().join("order-2.yaml").is_file());

    shop.workspace.save(&device, folder("Con 2"), None).unwrap();
    assert!(shop.dir().join("con-2/folder.yaml").is_file());
    shop.workspace
        .save(&second, request("Order 2"), None)
        .unwrap();
    assert!(shop.dir().join("order-2.yaml").is_file());
    assert!(!shop.dir().join("order-2-2.yaml").exists());
    assert_eq!(shop.workspace.get(&second).unwrap().doc.name(), "Order 2");
    assert_eq!(shop.workspace.get(&first).unwrap().doc.name(), "Order");
}
