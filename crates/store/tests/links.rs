//! A request following another request: the file only holds its own parts, everywhere else sees all
//! of it.

mod support;

use s1post_store::{
    BodyDoc, BodyKind, Doc, Field, LinkDoc, LinkPart, Place, RequestDoc, Save, StoreError,
    Workspace,
};
use support::{Shop, collection, folder, text_of};

fn doc(request: RequestDoc) -> Doc {
    Doc::Request(Box::new(request))
}

fn login() -> RequestDoc {
    RequestDoc {
        name: "Đăng nhập 🔑".into(),
        method: "POST".into(),
        url: "{{host}}/sign-in".into(),
        headers: vec![Field::new("X-Channel", "web")],
        body: json_body("{\"ten\": \"Lan\"}"),
        ..RequestDoc::default()
    }
}

fn json_body(text: &str) -> BodyDoc {
    BodyDoc {
        kind: BodyKind::Json,
        text: text.into(),
        ..BodyDoc::default()
    }
}

/// Pastes a linked copy of `origin` at the end of the collection.
fn paste_link(shop: &mut Shop, origin: &str) -> String {
    let tree = shop.workspace.tree(origin).unwrap().as_links();
    let place = shop.root();
    shop.workspace.insert(&tree, &place).unwrap()
}

fn change(shop: &mut Shop, id: &str, edit: impl FnOnce(&mut RequestDoc)) {
    let mut request = shop.request(id);
    edit(&mut request);
    let revision = shop.workspace.get(id).unwrap().revision.clone();
    shop.workspace
        .save(id, doc(request), Some(&revision))
        .unwrap();
}

fn file_of(shop: &Shop, id: &str) -> String {
    text_of(&shop.workspace.get(id).unwrap().path)
}

#[test]
fn a_copy_shows_everything_but_its_file_only_names_the_origin() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    let link = Some(LinkDoc {
        to: origin.clone(),
        own: vec![],
    });
    assert_eq!(shop.request(&copy), RequestDoc { link, ..login() });
    let expected =
        format!("kind: request\nid: {copy}\norder: 2000\nlink:\n  to: {origin}\n  own: []\n");
    assert_eq!(file_of(&shop, &copy), expected);
    let path = &shop.workspace.get(&copy).unwrap().path;
    assert!(path.ends_with("dang-nhap-key-2.yaml"), "{}", path.display());
}

#[test]
fn editing_the_origin_changes_every_copy_and_is_reported() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    let far = paste_link(&mut shop, &copy);
    let seen = shop.workspace.get(&far).unwrap().revision.clone();
    shop.workspace.take_change();

    change(&mut shop, &origin, |request| {
        request.url = "{{host}}/v2".into()
    });
    assert_eq!(shop.request(&copy).url, "{{host}}/v2");
    assert_eq!(shop.request(&far).url, "{{host}}/v2");
    assert_ne!(shop.workspace.get(&far).unwrap().revision, seen);
    let mut told = shop.workspace.take_change().changed;
    told.sort();
    let mut expected = vec![origin, copy, far];
    expected.sort();
    assert_eq!(told, expected);
}

#[test]
fn what_is_edited_in_the_copy_becomes_its_own() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    change(&mut shop, &copy, |request| request.body = json_body("{}"));
    let link = shop.request(&copy).link.unwrap();
    assert_eq!(link.own, [LinkPart::Body]);
    let text = file_of(&shop, &copy);
    assert!(text.contains("  text: \"{}\"\n"), "{text}");
    assert!(!text.contains("sign-in"), "{text}");

    change(&mut shop, &origin, |request| {
        request.body = json_body("[]");
        request.method = "PUT".into();
    });
    assert_eq!(shop.request(&copy).body, json_body("{}"));
    assert_eq!(shop.request(&copy).method, "PUT");

    // Dropping its own part makes it follow the original again.
    change(&mut shop, &copy, |request| {
        request.body = json_body("[]");
        request.link.as_mut().unwrap().own.clear();
    });
    assert_eq!(shop.request(&copy).body, json_body("[]"));
    assert!(!file_of(&shop, &copy).contains("body"));
}

#[test]
fn saving_a_copy_opened_before_the_origin_changed_keeps_following() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    let mut opened = shop.request(&copy);
    let revision = shop.workspace.get(&copy).unwrap().revision.clone();
    change(&mut shop, &origin, |request| {
        request.url = "{{host}}/v2".into()
    });

    opened.scripts.before_request = "// own".into();
    opened.link.as_mut().unwrap().own.push(LinkPart::Scripts);
    shop.workspace
        .save(&copy, doc(opened), Some(&revision))
        .unwrap();
    let now = shop.request(&copy);
    assert_eq!(now.url, "{{host}}/v2");
    assert_eq!(now.scripts.before_request, "// own");
    assert_eq!(now.link.unwrap().own, [LinkPart::Scripts]);
}

#[test]
fn an_origin_and_its_copies_saved_together_stay_linked() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    let far = paste_link(&mut shop, &copy);
    change(&mut shop, &far, |request| {
        request.scripts.before_request = "// web".into()
    });
    let ids = [origin, copy, far];
    let before = ids.each_ref().map(|id| shop.request(id));
    let save_all = |shop: &mut Shop, docs: &[RequestDoc]| {
        let saves = ids.iter().zip(docs).map(|(id, request)| Save {
            id: id.clone(),
            doc: doc(request.clone()),
            expected: None,
        });
        shop.workspace.save_all(saves.collect()).unwrap();
    };

    // As when replacing text across the workspace: each one is written back with its content from
    // the start.
    let mut after = before.clone();
    after[0].url = "{{host}}/v2".into();
    after[2].scripts.before_request = "// app".into();
    save_all(&mut shop, &after);
    let [_, copy, far] = ids.each_ref().map(|id| shop.request(id));
    assert_eq!(copy.link.unwrap().own, []);
    assert_eq!(far.url, "{{host}}/v2");
    assert_eq!(far.link.unwrap().own, [LinkPart::Scripts]);

    // Undo brings the original back at the same time, so matching the old original is not an own
    // part.
    save_all(&mut shop, &before);
    assert_eq!(ids.each_ref().map(|id| shop.request(id)), before);
}

#[test]
fn two_requests_cannot_follow_each_other() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    for to in [&origin, &copy] {
        let mut request = shop.request(&origin);
        request.link = Some(LinkDoc {
            to: to.clone(),
            own: vec![],
        });
        let refused = shop.workspace.save(&origin, doc(request), None);
        assert!(matches!(refused, Err(StoreError::Refused(_))));
        let refused = shop.workspace.relink(&origin, to);
        assert!(matches!(refused, Err(StoreError::Refused(_))));
    }

    // The user can still write a loop by hand; the app must not hang.
    let path = shop.workspace.get(&origin).unwrap().path.clone();
    let text = text_of(&path) + &format!("link:\n  to: {copy}\n");
    std::fs::write(&path, text).unwrap();
    shop.workspace.reload().unwrap();
    let lost = |id: &str| shop.workspace.get(id).unwrap().lost_origin;
    assert!(lost(&origin) || lost(&copy));
    assert_eq!(shop.request(&copy).url, "{{host}}/sign-in");
}

#[test]
fn removing_the_origin_leaves_copies_whole_and_undo_links_them_again() {
    let mut shop = Shop::new();
    let group = shop.add(folder("Origin"));
    let place = shop.inside(&group);
    let origin = shop.workspace.add(doc(login()), &place).unwrap();
    let copy = paste_link(&mut shop, &origin);
    let edited = paste_link(&mut shop, &origin);
    let trash = shop.trash();
    let removed = shop.workspace.remove(&group, &trash).unwrap();
    assert_eq!(removed.detached, 2);
    assert_eq!(shop.request(&copy), login());
    assert!(file_of(&shop, &copy).contains("Đăng nhập"));

    change(&mut shop, &edited, |request| request.url = "/own".into());
    let place = removed.place.clone();
    shop.workspace.restore(&removed, &place).unwrap();
    assert_eq!(shop.request(&copy).link.unwrap().to, origin);
    assert_eq!(shop.request(&edited).link, None);
    assert_eq!(shop.request(&edited).url, "/own");
}

#[test]
fn links_broken_before_the_removal_work_again_after_it_returns() {
    let mut shop = Shop::new();
    let group = shop.add(folder("Group"));
    let place = shop.inside(&group);
    let origin = shop.workspace.add(doc(login()), &place).unwrap();
    let copy = paste_link(&mut shop, &origin);
    // Someone deletes the linked request's file by hand, then brings it back while the original is
    // in the trash.
    let path = shop.workspace.get(&copy).unwrap().path.clone();
    let text = text_of(&path);
    std::fs::remove_file(&path).unwrap();
    shop.workspace.reload().unwrap();
    let trash = shop.trash();
    let removed = shop.workspace.remove(&group, &trash).unwrap();
    std::fs::write(&path, text).unwrap();
    shop.workspace.reload().unwrap();
    assert!(shop.workspace.get(&copy).unwrap().lost_origin);
    let place = removed.place.clone();
    shop.workspace.restore(&removed, &place).unwrap();
    assert!(!shop.workspace.get(&copy).unwrap().lost_origin);
    assert_eq!(shop.request(&copy).url, "{{host}}/sign-in");
}

#[test]
fn a_copy_in_the_trash_survives_the_loss_of_its_origin() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    let trash = shop.trash();
    let removed = shop.workspace.remove(&copy, &trash).unwrap();
    let peek = Workspace::peek(&removed).unwrap();
    assert_eq!(peek.get(&copy).unwrap().doc.name(), "Đăng nhập 🔑");
    shop.workspace.remove(&origin, &trash).unwrap();
    let place = removed.place.clone();
    shop.workspace.restore(&removed, &place).unwrap();
    assert_eq!(shop.request(&copy), login());
}

#[test]
fn an_origin_lost_outside_the_app_is_shown_and_can_be_replaced() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    change(&mut shop, &copy, |request| request.body = json_body("{}"));
    std::fs::remove_file(&shop.workspace.get(&origin).unwrap().path).unwrap();
    shop.workspace.reload().unwrap();
    assert!(shop.workspace.get(&copy).unwrap().lost_origin);
    let left = shop.request(&copy);
    assert_eq!(left.body, json_body("{}"));
    assert_eq!(left.name, "dang-nhap-key-2");

    // Saving again must not turn the file name into a name the user chose.
    change(&mut shop, &copy, |request| request.url = "/x".into());
    assert!(!file_of(&shop, &copy).contains("name:"));

    let other = shop.add(doc(RequestDoc {
        name: "Other".into(),
        ..login()
    }));
    shop.workspace.relink(&copy, &other).unwrap();
    let entry = shop.workspace.get(&copy).unwrap();
    assert!(!entry.lost_origin);
    assert_eq!(entry.doc.name(), "Other");
    assert_eq!(shop.request(&copy).body, json_body("{}"));
    assert_eq!(shop.request(&copy).url, "/x");
}

#[test]
fn copying_a_folder_keeps_links_inside_it() {
    let mut shop = Shop::new();
    let group = shop.add(folder("Group"));
    let place = shop.inside(&group);
    let origin = shop.workspace.add(doc(login()), &place).unwrap();
    let link = shop.workspace.tree(&origin).unwrap().as_links();
    shop.workspace.insert(&link, &place).unwrap();
    let twin = shop.workspace.duplicate(&group, "Group 2").unwrap();
    let children = shop.workspace.get(&twin).unwrap().children.clone();
    assert_eq!(shop.request(&children[1]).link.unwrap().to, children[0]);
    assert_ne!(children[0], origin);
}

#[test]
fn a_copy_and_its_origin_added_together_stay_linked_in_any_order() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    let trees = [&copy, &origin].map(|id| shop.workspace.tree(id).unwrap());
    let mut other = Shop::new();
    let place = other.root();
    let ids = other.workspace.insert_all(&trees, &place).unwrap();
    assert_eq!(ids, [copy.clone(), origin.clone()]);
    assert_eq!(other.request(&copy).link.unwrap().to, origin);
    // Copying again to the same place: the IDs change and the link follows the new ones.
    let place = shop.root();
    let twins = shop.workspace.insert_all(&trees, &place).unwrap();
    assert_eq!(shop.request(&twins[0]).link.unwrap().to, twins[1]);
}

#[test]
fn a_copy_taken_to_another_workspace_becomes_a_plain_request() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let copy = paste_link(&mut shop, &origin);
    let tree = shop.workspace.tree(&copy).unwrap();
    let mut other = Shop::new();
    let place = other.root();
    let id = other.workspace.insert(&tree, &place).unwrap();
    assert_eq!(other.request(&id), login());
}

#[test]
fn parts_written_by_hand_count_as_own() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    let text = format!("name: Tay\nlink:\n  to: {origin}\nheaders:\n  - name: A\n    value: b\n");
    std::fs::write(shop.dir().join("typed.yaml"), text).unwrap();
    shop.workspace.reload().unwrap();
    let request = shop.request(&shop.child("Tay"));
    assert_eq!(request.headers, [Field::new("A", "b")]);
    assert_eq!(request.url, "{{host}}/sign-in");
    assert_eq!(
        request.link.unwrap().own,
        [LinkPart::Name, LinkPart::Headers]
    );
}

#[test]
fn moving_and_sorting_can_be_taken_back() {
    let mut shop = Shop::new();
    let other = shop
        .workspace
        .add(collection("Depot"), &Place::default())
        .unwrap();
    let ids: Vec<String> = ["B", "A", "C"]
        .iter()
        .map(|name| shop.add(support::request(name)))
        .collect();
    let picked = [ids[2].clone(), ids[0].clone()];
    let place = shop.inside(&other);
    let old = shop.workspace.relocate(&picked, &place).unwrap();
    assert_eq!(shop.names(&other), ["C", "B"]);
    shop.workspace.put_back(&old).unwrap();
    assert_eq!(shop.top(), ["B", "A", "C"]);
    assert!(shop.names(&other).is_empty());

    let sorted = [ids[1].clone(), ids[0].clone(), ids[2].clone()];
    let place = shop.root();
    let old = shop.workspace.relocate(&sorted, &place).unwrap();
    assert_eq!(shop.top(), ["A", "B", "C"]);
    shop.workspace.put_back(&old).unwrap();
    assert_eq!(shop.top(), ["B", "A", "C"]);
}

#[test]
fn files_for_a_backup_are_the_ones_on_disk() {
    let mut shop = Shop::new();
    let origin = shop.add(doc(login()));
    paste_link(&mut shop, &origin);
    shop.add(support::request("Collection"));
    let inner = shop.add(folder("Orders"));
    let place = shop.inside(&inner);
    for _ in 0..2 {
        shop.workspace
            .add(support::request("Same name"), &place)
            .unwrap();
    }
    shop.workspace
        .add(collection("Cửa hàng"), &Place::default())
        .unwrap();
    let trees: Vec<_> = shop
        .workspace
        .collections()
        .iter()
        .map(|id| shop.workspace.tree(id).unwrap())
        .collect();
    let files = Workspace::files_of(trees, vec![], None).unwrap();
    assert_eq!(files.len(), 8);
    for (path, text) in files {
        assert_eq!(
            text_of(&shop.workspace.root().join(&path)),
            text,
            "{}",
            path.display()
        );
    }
}
