//! Logs of mock runs.

use s1post_local::{Db, KEPT_CALLS, MockCallFilter, MockCallRow, NewMockRun};
use serde_json::json;

fn run(db: &Db, owner: &str, source: &str) -> i64 {
    db.start_mock_run(
        "w",
        &NewMockRun {
            kind: "mock".into(),
            owner: owner.into(),
            name: "Đơn hàng".into(),
            source: source.into(),
            port: 4500,
        },
    )
    .unwrap()
}

fn call(seq: u64, method: &str, path: &str, status: u16) -> MockCallRow {
    MockCallRow {
        seq,
        at: seq as i64 * 10,
        kind: "call".into(),
        method: method.into(),
        path: path.into(),
        status,
        row: format!("{{\"seq\":{seq}}}"),
        detail: Some(format!("chi tiết {seq}").into_bytes()),
    }
}

#[test]
fn calls_come_back_newest_first_and_can_be_filtered() {
    let db = Db::in_memory().unwrap();
    let id = run(&db, "m", "app");
    let calls = [
        call(1, "GET", "/Đơn", 200),
        call(2, "POST", "/orders?q=1", 404),
        call(3, "GET", "/orders", 500),
    ];
    db.add_mock_calls(id, &calls, &json!({"total": 3})).unwrap();
    let seqs = |filter: MockCallFilter| -> Vec<u64> {
        let found = db.mock_calls(id, &filter, 10).unwrap();
        found.iter().map(|call| call.seq).collect()
    };
    assert_eq!(seqs(MockCallFilter::default()), [3, 2, 1]);
    let filter = |change: fn(&mut MockCallFilter)| {
        let mut filter = MockCallFilter::default();
        change(&mut filter);
        filter
    };
    assert_eq!(seqs(filter(|f| f.method = "get".into())), [3, 1]);
    assert_eq!(seqs(filter(|f| f.status = Some((400, 499)))), [2]);
    assert!(seqs(filter(|f| f.status = Some((0, 0)))).is_empty());
    assert_eq!(
        seqs(filter(|f| (f.since, f.until) = (Some(20), Some(20)))),
        [2]
    );
    assert_eq!(seqs(filter(|f| f.before = Some(3))), [2, 1]);
    let details = |filter: MockCallFilter| -> usize {
        let found = db.mock_calls(id, &filter, 10).unwrap();
        found.iter().filter(|call| call.detail.is_some()).count()
    };
    assert_eq!(details(MockCallFilter::default()), 0);
    assert_eq!(details(filter(|f| f.with_detail = true)), 3);
    let one = db.mock_call(id, 2).unwrap().unwrap();
    assert_eq!(one.detail.unwrap(), "chi tiết 2".as_bytes());
    assert_eq!(db.mock_runs("w", Some("m")).unwrap()[0].counts["total"], 3);
    db.clear_mock_calls("w", id).unwrap();
    assert!(seqs(MockCallFilter::default()).is_empty());
}

#[test]
fn only_the_newest_calls_and_runs_are_kept() {
    let db = Db::in_memory().unwrap();
    let id = run(&db, "m", "app");
    let many: Vec<_> = (1..=KEPT_CALLS + 3)
        .map(|seq| call(seq, "GET", "/a", 200))
        .collect();
    db.add_mock_calls(id, &many, &json!({})).unwrap();
    let kept = db
        .mock_calls(id, &MockCallFilter::default(), 10_000)
        .unwrap();
    assert_eq!(kept.len() as u64, KEPT_CALLS);
    assert_eq!(kept.last().unwrap().seq, 4);
    db.finish_mock_run(id, "stopped").unwrap();
    for source in ["app", "app", "run", "run"] {
        let id = run(&db, "m", source);
        db.finish_mock_run(id, "stopped").unwrap();
    }
    db.trim_mock_runs("w", "m", 1).unwrap();
    let left = db.mock_runs("w", None).unwrap();
    let sources: Vec<&str> = left.iter().map(|one| one.source.as_str()).collect();
    assert_eq!(sources, ["run", "app"]);
}

#[test]
fn removed_runs_can_come_back_until_the_app_is_opened_again() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("s1post.db");
    let db = Db::open(&path).unwrap();
    let mine = run(&db, "m", "app");
    let theirs = run(&db, "m", "cli");
    assert_eq!(
        db.remove_mock_runs("w", &[mine]).unwrap(),
        0,
        "still running"
    );
    db.finish_mock_run(mine, "stopped").unwrap();
    assert_eq!(db.remove_mock_runs("w", &[mine]).unwrap(), 1);
    assert_eq!(db.restore_mock_runs("w", &[mine]).unwrap(), 1);
    let running = run(&db, "m", "app");
    drop(db);
    let db = Db::open(&path).unwrap();
    let state = |id| db.mock_run("w", id).unwrap().unwrap().state;
    assert_eq!(state(running), "interrupted");
    // The CLI may still be running beside the app.
    assert_eq!(state(theirs), "running");
    assert_eq!(state(mine), "stopped");
}
