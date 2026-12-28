use std::collections::HashMap;

use serde_json::json;

use super::*;

#[derive(Default)]
struct World {
    rows: HashMap<&'static str, Row>,
    rights: HashMap<&'static str, &'static [Want]>,
    create: bool,
}

const ALL: &[Want] = &[Want::See, Want::Edit, Want::Remove];

impl Tree for World {
    fn row(&self, id: &str) -> Option<Row> {
        self.rows.get(id).cloned()
    }
    fn has_children(&self, id: &str) -> bool {
        self.rows
            .values()
            .any(|row| !row.deleted && row.place.parent.as_deref() == Some(id))
    }
}

impl Rights for World {
    fn may(&self, root: &str, want: Want) -> bool {
        match want {
            Want::Create => self.create,
            _ => self.rights.get(root).is_some_and(|can| can.contains(&want)),
        }
    }
}

fn row(root: &str, parent: Option<&str>) -> Row {
    Row {
        kind: if parent.is_none() {
            "collection"
        } else {
            "folder"
        }
        .into(),
        root: root.into(),
        place: Place {
            parent: parent.map(Into::into),
            order: 1,
        },
        content_rev: 10,
        place_rev: 20,
        deleted: false,
    }
}

/// c1 > f1 > f2, with c2 on its own; this person can do everything in c1 and only view c2.
fn world() -> World {
    World {
        rows: HashMap::from([
            ("c1", row("c1", None)),
            ("f1", row("c1", Some("c1"))),
            ("f2", row("c1", Some("f1"))),
            ("c2", row("c2", None)),
            ("g2", row("c2", Some("c2"))),
            ("c3", row("c3", None)),
        ]),
        rights: HashMap::from([("c1", ALL), ("c2", &[Want::See] as &[_])]),
        create: false,
    }
}

fn edit(id: &str) -> Op {
    Op {
        id: id.into(),
        kind: "folder".into(),
        base_content: Some(10),
        base_place: None,
        content: json!({"kind": "folder"}).as_object().cloned(),
        place: None,
        delete: false,
    }
}

fn place(parent: Option<&str>) -> Option<Place> {
    Some(Place {
        parent: parent.map(Into::into),
        order: 2,
    })
}

fn move_to(id: &str, parent: Option<&str>) -> Op {
    Op {
        content: None,
        base_content: None,
        base_place: Some(20),
        place: place(parent),
        ..edit(id)
    }
}

fn remove(id: &str) -> Op {
    Op {
        content: None,
        base_place: Some(20),
        delete: true,
        ..edit(id)
    }
}

fn create(id: &str, parent: Option<&str>) -> Op {
    Op {
        base_content: None,
        place: place(parent),
        ..edit(id)
    }
}

fn write(root: &str) -> Result<Verdict, Outcome> {
    Ok(Verdict::Write { root: root.into() })
}

#[test]
fn an_edit_on_the_seen_version_goes_in() {
    assert_eq!(judge(&world(), &world(), &edit("f1")), write("c1"));
}

#[test]
fn something_out_of_sight_reads_as_a_taken_id() {
    assert_eq!(judge(&world(), &world(), &edit("c3")), Err(Outcome::Taken));
}

#[test]
fn a_viewer_may_not_edit_and_an_editor_without_remove_may_not_delete() {
    assert_eq!(judge(&world(), &world(), &edit("g2")), Err(Outcome::Denied));
    let mut w = world();
    w.rights.insert("c1", &[Want::See, Want::Edit]);
    assert_eq!(judge(&w, &w, &remove("f2")), Err(Outcome::Denied));
}

#[test]
fn an_old_base_is_stale_for_each_part_on_its_own() {
    let w = world();
    let old_content = Op {
        base_content: Some(9),
        ..edit("f1")
    };
    let old_place = Op {
        base_place: Some(19),
        ..move_to("f2", Some("c1"))
    };
    let delete_with_old_place = Op {
        base_place: Some(19),
        ..remove("f2")
    };
    for op in [old_content, old_place, delete_with_old_place] {
        assert_eq!(judge(&w, &w, &op), Err(Outcome::Stale), "{op:?}");
    }
    // Changing text does not need the position, moving does not need the text.
    assert_eq!(judge(&w, &w, &move_to("f2", Some("c1"))), write("c1"));
}

#[test]
fn deleting_what_is_already_gone_answers_done() {
    let mut w = world();
    w.rows.get_mut("f2").unwrap().deleted = true;
    let already = Outcome::Done {
        content_rev: 10,
        place_rev: 20,
    };
    assert_eq!(judge(&w, &w, &remove("f2")), Ok(Verdict::Already(already)));
}

#[test]
fn reviving_needs_both_bases_and_a_forgotten_item_needs_both_parts() {
    let mut w = world();
    w.rows.get_mut("f2").unwrap().deleted = true;
    assert_eq!(judge(&w, &w, &edit("f2")), Err(Outcome::Stale));
    let revived = Op {
        base_place: Some(20),
        ..edit("f2")
    };
    assert_eq!(judge(&w, &w, &revived), write("c1"));
    let gone = edit("never");
    assert_eq!(judge(&w, &w, &gone), Err(Outcome::Stale));
    assert_eq!(judge(&w, &w, &create("never", Some("f1"))), write("c1"));
}

#[test]
fn reviving_without_a_place_still_asks_about_the_old_place() {
    let revive = Op {
        base_place: Some(20),
        ..edit("f2")
    };
    let mut w = world();
    w.rows.get_mut("f2").unwrap().deleted = true;
    w.rows.get_mut("f1").unwrap().deleted = true;
    assert_eq!(judge(&w, &w, &revive), Err(Outcome::ParentGone));
    // The parent folder moved to c2, where this person can only view: restoring there would add an
    // item to c2.
    *w.rows.get_mut("f1").unwrap() = row("c2", Some("c2"));
    assert_eq!(judge(&w, &w, &revive), Err(Outcome::Denied));
    w.rights.insert("c2", ALL);
    assert_eq!(judge(&w, &w, &revive), write("c2"));
}

#[test]
fn a_folder_with_something_inside_is_not_deleted() {
    let w = world();
    assert_eq!(judge(&w, &w, &remove("f1")), Err(Outcome::HasChildren));
    assert_eq!(judge(&w, &w, &remove("f2")), write("c1"));
}

#[test]
fn a_folder_may_not_move_into_itself() {
    let w = world();
    assert_eq!(
        judge(&w, &w, &move_to("f1", Some("f2"))),
        Err(Outcome::Cycle)
    );
    assert_eq!(
        judge(&w, &w, &move_to("f1", Some("f1"))),
        Err(Outcome::Cycle)
    );
}

#[test]
fn a_cycle_already_in_the_tree_does_not_hang() {
    let mut w = world();
    w.rows.get_mut("f1").unwrap().place.parent = Some("f2".into());
    assert_eq!(
        judge(&w, &w, &create("new", Some("f2"))),
        Err(Outcome::Cycle)
    );
}

#[test]
fn a_parent_that_is_missing_deleted_or_hidden_reads_the_same() {
    let mut w = world();
    for parent in ["nowhere", "c3"] {
        let op = create("new", Some(parent));
        assert_eq!(judge(&w, &w, &op), Err(Outcome::ParentGone), "{parent}");
    }
    w.rows.get_mut("f2").unwrap().deleted = true;
    assert_eq!(
        judge(&w, &w, &create("new", Some("f2"))),
        Err(Outcome::ParentGone)
    );
}

#[test]
fn moving_asks_about_both_the_old_place_and_the_new_one() {
    let w = world();
    assert_eq!(
        judge(&w, &w, &move_to("f2", Some("c2"))),
        Err(Outcome::Denied)
    );
    assert_eq!(
        judge(&w, &w, &move_to("g2", Some("c1"))),
        Err(Outcome::Denied)
    );
}

#[test]
fn a_new_top_level_item_asks_about_the_whole_workspace() {
    let mut w = world();
    assert_eq!(judge(&w, &w, &create("c9", None)), Err(Outcome::Denied));
    assert_eq!(judge(&w, &w, &move_to("f2", None)), Err(Outcome::Denied));
    w.create = true;
    assert_eq!(judge(&w, &w, &create("c9", None)), write("c9"));
}

#[test]
fn the_kind_of_a_top_level_item_is_fixed() {
    let w = world();
    let op = Op {
        kind: "secret".into(),
        ..edit("c1")
    };
    assert_eq!(judge(&w, &w, &op), Err(Outcome::Invalid));
    let nested = Op {
        kind: "request".into(),
        ..edit("f1")
    };
    assert_eq!(judge(&w, &w, &nested), write("c1"));
}
