use super::*;
use crate::{Db, FileKey};

fn seen(value: &str, item: &str) -> ScanSeen {
    ScanSeen {
        value: value.into(),
        rule: "field".into(),
        confidence: "medium".into(),
        masked: "••••••".into(),
        place: ScanPlaceRow {
            item: item.into(),
            pointer: "/url".into(),
            ..ScanPlaceRow::default()
        },
        ..ScanSeen::default()
    }
}

fn database() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let key = std::sync::Arc::new(FileKey(dir.path().join("key")));
    let db = Db::open_with(&dir.path().join("db"), key).unwrap();
    (dir, db)
}

#[test]
fn a_value_is_grouped_across_workspaces_and_comes_back_when_seen_again() {
    let (_dir, db) = database();
    db.record_scan("one", 3, &[seen("a", "x"), seen("b", "x2")])
        .unwrap();
    db.record_scan("hai", 1, &[seen("a", "y")]).unwrap();
    let values = db.scan_values().unwrap();
    let a = values.iter().find(|one| one.key == "a").unwrap();
    assert_eq!(
        (a.places, a.workspaces.len(), a.status.as_str()),
        (2, 2, "new")
    );

    db.store_scan_values("one", &["a".into()], &[]).unwrap();
    let still = db.scan_values().unwrap();
    assert_eq!(
        still.iter().find(|one| one.key == "a").unwrap().status,
        "new"
    );
    let left = [("y".to_owned(), "/url".to_owned())];
    db.store_scan_values("hai", &["a".into()], &left).unwrap();
    let kept = db.scan_values().unwrap();
    let a = kept.iter().find(|one| one.key == "a").unwrap();
    assert_eq!((a.places, a.status.as_str()), (1, "new"));
    let taken = db.store_scan_values("hai", &["a".into()], &[]).unwrap();
    let stored = db.scan_values().unwrap();
    assert_eq!(
        stored.iter().find(|one| one.key == "a").unwrap().status,
        "stored"
    );
    db.restore_scan_places(&taken).unwrap();
    let back = db.scan_values().unwrap();
    let a = back.iter().find(|one| one.key == "a").unwrap();
    assert_eq!((a.places, a.status.as_str()), (1, "new"));

    // Seen again means new; an unhandled value that is gone is no longer reported.
    db.record_scan("one", 3, &[seen("a", "x")]).unwrap();
    let values = db.scan_values().unwrap();
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].status, "new");
    assert_eq!(db.scan_runs().unwrap().len(), 2);
}

#[test]
fn a_committed_or_handled_value_is_kept_after_it_leaves_the_files() {
    let (_dir, db) = database();
    db.record_scan("one", 1, &[seen("a", "x"), seen("b", "y")])
        .unwrap();
    db.set_scan_status(&["a".into()], "revoked", "key rotated")
        .unwrap();
    db.mark_scan_committed(&seen("b", "y")).unwrap();
    db.record_scan("one", 1, &[]).unwrap();
    let values = db.scan_values().unwrap();
    assert_eq!(values.len(), 2);
    assert!(
        values
            .iter()
            .all(|one| one.places == 0 && one.workspaces.is_empty())
    );
    db.erase_workspace("one").unwrap();
    assert!(db.scan_runs().unwrap().is_empty());
}

#[test]
fn finding_it_in_the_history_does_not_undo_what_was_done_about_it() {
    let (_dir, db) = database();
    db.record_scan("one", 1, &[seen("a", "x")]).unwrap();
    db.store_scan_values("one", &["a".into()], &[]).unwrap();
    db.mark_scan_committed(&seen("a", "x")).unwrap();
    let values = db.scan_values().unwrap();
    assert_eq!(
        (values[0].status.as_str(), values[0].committed),
        ("stored", true)
    );
}
