use rusqlite::Connection;
use s1post_local::{Db, INTERRUPTED, NewRun, NewRunItem, RUNNING};
use serde_json::{Value, json};

fn started(name: &str, at: i64) -> NewRun {
    NewRun {
        at,
        name: name.into(),
        targets: vec!["cua-hang".into()],
        source: "app".into(),
        state: RUNNING.into(),
        config: json!({ "threads": 1 }),
        items: json!([]),
        ..NewRun::default()
    }
}

fn items(from: u32, count: u32) -> Vec<NewRunItem> {
    (from..from + count)
        .map(|seq| NewRunItem {
            seq,
            row: json!({ "seq": seq }).to_string(),
            detail: format!("chi tiết {seq} 🎉").into_bytes(),
            body: (seq % 2 == 0).then(|| vec![0, 159, seq as u8]),
        })
        .collect()
}

fn finished(db: &Db, name: &str, at: i64) -> i64 {
    let id = db.start_run("w", &started(name, at)).unwrap();
    db.finish_run(id, "completed", 12.5, &json!({ "passed": 1 }), &json!({}))
        .unwrap();
    id
}

fn names(db: &Db) -> Vec<String> {
    let runs = db.runs("w").unwrap();
    runs.into_iter().map(|run| run.name).collect()
}

#[test]
fn results_are_there_before_the_run_ends() {
    let db = Db::in_memory().unwrap();
    let id = db.start_run("w", &started("Mua hàng", 5)).unwrap();
    db.add_run_items(id, &items(0, 3), &json!({ "passed": 3 }), 7.0)
        .unwrap();
    db.add_run_items(id, &items(3, 2), &json!({ "passed": 5 }), 9.0)
        .unwrap();
    let run = db.run("w", id).unwrap().unwrap();
    assert_eq!(
        (run.record.state.as_str(), run.record.elapsed),
        (RUNNING, 9.0)
    );
    assert_eq!(run.record.counts, json!({ "passed": 5 }));
    assert_eq!(run.summary, None);
    let rows = |from, limit| -> Vec<Value> {
        let rows = db.run_rows(id, from, limit).unwrap();
        rows.iter()
            .map(|row| serde_json::from_str(row).unwrap())
            .collect()
    };
    assert_eq!(rows(3, 10), [json!({ "seq": 3 }), json!({ "seq": 4 })]);
    assert_eq!(rows(0, 1), [json!({ "seq": 0 })]);
    let part = db.run_item(id, 2).unwrap().unwrap();
    assert_eq!(part.detail, "chi tiết 2 🎉".as_bytes());
    assert_eq!(part.body, Some(vec![0, 159, 2]));
    assert_eq!(db.run_item(id, 1).unwrap().unwrap().body, None);
    assert_eq!(db.run_item(id, 99).unwrap(), None);
    assert!(db.run("khac", id).unwrap().is_none());
}

#[test]
fn a_run_cut_short_is_marked_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let db = Db::open(&path).unwrap();
    let id = db.start_run("w", &started("Dở dang", 1)).unwrap();
    db.add_run_items(id, &items(0, 2), &json!({ "passed": 2 }), 3.0)
        .unwrap();
    let done = finished(&db, "Xong", 2);
    drop(db);
    let db = Db::open(&path).unwrap();
    assert_eq!(db.run("w", id).unwrap().unwrap().record.state, INTERRUPTED);
    assert_eq!(db.run_rows(id, 0, 10).unwrap().len(), 2);
    assert_eq!(
        db.run("w", done).unwrap().unwrap().record.state,
        "completed"
    );
}

#[test]
fn removed_runs_come_back_until_they_are_purged() {
    let db = Db::in_memory().unwrap();
    let (a, b) = (finished(&db, "A", 1), finished(&db, "B", 2));
    assert_eq!(names(&db), ["B", "A"]);
    assert_eq!(db.remove_runs("khac", &[a]).unwrap(), 0);
    assert_eq!(db.remove_runs("w", &[a, b]).unwrap(), 2);
    assert!(names(&db).is_empty() && db.run("w", a).unwrap().is_none());
    assert_eq!(db.restore_runs("w", &[a]).unwrap(), 1);
    db.purge_runs(i64::MAX).unwrap();
    assert_eq!(db.restore_runs("w", &[b]).unwrap(), 0);
    assert_eq!(names(&db), ["A"]);
}

#[test]
fn only_the_latest_runs_are_kept_and_a_running_one_is_never_dropped() {
    let db = Db::in_memory().unwrap();
    let running = db.start_run("w", &started("Đang chạy", 0)).unwrap();
    db.add_run_items(running, &items(0, 1), &json!({}), 1.0)
        .unwrap();
    let old = finished(&db, "Cũ", 1);
    db.add_run_items(old, &items(0, 1), &json!({}), 1.0)
        .unwrap();
    finished(&db, "Giữa", 2);
    finished(&db, "Mới", 3);
    assert_eq!(db.trim_runs("w", 2).unwrap(), 1);
    assert_eq!(names(&db), ["Mới", "Giữa", "Đang chạy"]);
    assert!(db.run_rows(old, 0, 9).unwrap().is_empty());
    assert_eq!(db.run_item(old, 0).unwrap(), None);
    // Deleting while it is still recording must not lose the place being written to.
    assert_eq!(db.remove_runs("w", &[running]).unwrap(), 0);
}

#[test]
fn an_old_result_just_opened_from_a_file_outlives_older_runs() {
    let db = Db::in_memory().unwrap();
    finished(&db, "A", 100);
    finished(&db, "Từ file tháng trước", 1);
    finished(&db, "B", 101);
    assert_eq!(db.trim_runs("w", 2).unwrap(), 1);
    assert_eq!(names(&db), ["B", "Từ file tháng trước"]);
}

#[test]
fn erasing_a_workspace_takes_its_runs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let db = Db::open(&path).unwrap();
    let id = finished(&db, "A", 1);
    db.add_run_items(id, &items(0, 1), &json!({}), 1.0).unwrap();
    db.erase_workspace("w").unwrap();
    drop(db);
    let raw = Connection::open(&path).unwrap();
    for table in ["run", "run_item", "run_detail"] {
        let query = format!("SELECT count(*) FROM {table}");
        let count: i64 = raw.query_row(&query, [], |row| row.get(0)).unwrap();
        assert_eq!(count, 0, "{table}");
    }
}
