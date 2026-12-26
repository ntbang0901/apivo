use s1post_local::{Db, Key, LocalData, NewHistory, SecretInfo, TrashEntry};
use serde_json::json;

fn known(db: &Db) -> Vec<String> {
    let rows = db.workspaces().unwrap();
    rows.into_iter().map(|row| row.id).collect()
}

#[test]
fn the_last_opened_workspace_comes_first() {
    let db = Db::in_memory().unwrap();
    db.remember_workspace("a", "a", "/a", "A").unwrap();
    db.remember_workspace("b", "b", "/b", "B").unwrap();
    assert_eq!(known(&db), ["b", "a"]);
    std::thread::sleep(std::time::Duration::from_millis(3));
    db.remember_workspace("a", "a", "/moi", "A mới").unwrap();
    assert_eq!(known(&db), ["a", "b"]);
    let row = db.workspace("a").unwrap().unwrap();
    assert_eq!((row.path.as_str(), row.name.as_str()), ("/moi", "A mới"));
}

#[test]
fn opening_again_keeps_the_star_the_archive_and_the_colour() {
    let db = Db::in_memory().unwrap();
    db.remember_workspace("a", "a", "/a", "A").unwrap();
    db.star_workspace("a", true).unwrap();
    db.archive_workspace("a", true).unwrap();
    db.paint_workspace("a", Some(&json!({ "accent": "#2a9957" })))
        .unwrap();
    db.remember_workspace("a", "a", "/a", "A").unwrap();
    let row = db.workspace("a").unwrap().unwrap();
    assert!(row.starred && row.archived_at.is_some());
    assert_eq!(row.look, Some(json!({ "accent": "#2a9957" })));
    db.archive_workspace("a", false).unwrap();
    db.paint_workspace("a", None).unwrap();
    let row = db.workspace("a").unwrap().unwrap();
    assert_eq!((row.archived_at, row.look), (None, None));
}

#[test]
fn erasing_leaves_nothing_of_one_workspace_and_everything_of_the_others() {
    let db = Db::in_memory().unwrap();
    let key = Key::random().unwrap();
    for id in ["a", "ab"] {
        db.remember_workspace(id, id, "/a", "A").unwrap();
        db.set_state(id, "tab", Some(&json!(1))).unwrap();
        db.save_draft(id, "r", &json!({})).unwrap();
        db.set_local_value(id, "e", "token", Some(&json!("x")))
            .unwrap();
        db.save_cookies(id, &json!([])).unwrap();
        db.add_trash(&TrashEntry {
            id: format!("rac-{id}"),
            workspace: id.into(),
            removed_at: 1,
            kind: "request".into(),
            name: "R".into(),
            origin: json!({}),
        })
        .unwrap();
        db.add_history(id, &NewHistory::default()).unwrap();
        let owner = format!("values/{id}/e");
        db.put_secret(&key, &owner, "token", "gia-tri", &SecretInfo::default())
            .unwrap();
    }
    let full = LocalData {
        secrets: 1,
        drafts: 1,
        history: 1,
        trash: 1,
    };
    assert_eq!(db.local_data("a").unwrap(), full);
    db.erase_workspace("a").unwrap();
    assert_eq!(db.local_data("a").unwrap(), LocalData::default());
    assert!(db.states("a").unwrap().is_empty());
    assert!(db.cookies("a").unwrap().is_none());
    assert!(db.local_values("a", "e").unwrap().is_empty());
    assert_eq!(known(&db), ["ab"]);
    assert_eq!(db.local_data("ab").unwrap(), full);
}
