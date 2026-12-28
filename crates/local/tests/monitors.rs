use s1post_local::{Db, INTERRUPTED, NewPoint, NewRun, PointFilter, RUNNING};
use serde_json::{Value, json};

fn run(db: &Db, monitor: Option<&str>, at: i64) -> i64 {
    let new = NewRun {
        at,
        name: "Đơn hàng".into(),
        source: "app".into(),
        state: RUNNING.into(),
        config: json!({}),
        items: json!([]),
        counts: Value::Null,
        monitor: monitor.map(str::to_owned),
        trigger: monitor.map(|_| "schedule".to_owned()),
        ..NewRun::default()
    };
    let id = db.start_run("w", &new).unwrap();
    db.finish_run(id, "completed", 1.0, &json!({}), &json!({}))
        .unwrap();
    id
}

fn point(run: Option<i64>, at: i64, outcome: &str) -> NewPoint {
    NewPoint {
        run,
        at,
        trigger: "schedule".into(),
        outcome: outcome.into(),
        items: "[]".into(),
        ..NewPoint::default()
    }
}

#[test]
fn runs_of_a_monitor_do_not_push_out_the_runs_of_the_user() {
    let db = Db::in_memory().unwrap();
    let mine = run(&db, None, 1);
    for at in 0..60 {
        run(&db, Some("m"), at + 2);
    }
    db.trim_runs("w", 1).unwrap();
    db.remove_runs("w", &[mine + 1]).unwrap();
    db.purge_runs(i64::MAX).unwrap();
    let kept = db.runs("w").unwrap();
    assert_eq!(kept.iter().map(|run| run.id).collect::<Vec<_>>(), [mine]);
    assert_eq!(db.monitor_runs("w", "m", 100).unwrap().len(), 60);
}

#[test]
fn details_of_old_failed_runs_outlive_old_passed_ones() {
    let db = Db::in_memory().unwrap();
    let outcomes = ["failed", "passed", "error", "passed", "passed"];
    let runs: Vec<i64> = (0..)
        .zip(outcomes)
        .map(|(at, outcome)| {
            let id = run(&db, Some("m"), at);
            db.add_point("w", "m", &point(Some(id), at, outcome))
                .unwrap();
            id
        })
        .collect();
    db.trim_monitor_runs("w", "m", 2, 1, &["failed", "error"])
        .unwrap();
    let left: Vec<i64> = db
        .monitor_runs("w", "m", 10)
        .unwrap()
        .into_iter()
        .map(|run| run.id)
        .collect();
    assert_eq!(left, [runs[4], runs[3], runs[2]]);
}

#[test]
fn a_slot_is_claimed_once_and_a_changed_schedule_starts_over() {
    let db = Db::in_memory().unwrap();
    db.enable_monitor("w", "m", true, "*/5", 100).unwrap();
    let row = db.monitor_row("w", "m").unwrap().unwrap();
    assert_eq!((row.enabled, row.since, row.handled), (true, 100, 100));
    assert!(db.claim_slot("w", "m", 300).unwrap());
    assert!(!db.claim_slot("w", "m", 300).unwrap());

    // Enabling what is already on with the same schedule keeps the claimed slot.
    db.enable_monitor("w", "m", true, "*/5", 400).unwrap();
    assert_eq!(db.monitor_row("w", "m").unwrap().unwrap().handled, 300);
    db.enable_monitor("w", "m", true, "*/10", 500).unwrap();
    assert_eq!(db.monitor_row("w", "m").unwrap().unwrap().handled, 500);
    db.follow_schedule("w", "m", "@daily", 550).unwrap();
    assert_eq!(db.monitor_row("w", "m").unwrap().unwrap().since, 550);
    db.enable_monitor("w", "m", false, "@daily", 600).unwrap();
    // A tick that sees a new schedule just as the user pauses must not turn it back on.
    db.follow_schedule("w", "m", "*/10", 650).unwrap();
    let paused = db.monitor_row("w", "m").unwrap().unwrap();
    assert_eq!((paused.enabled, paused.since), (false, 550));
    db.enable_monitor("w", "m", true, "*/10", 700).unwrap();
    assert_eq!(db.monitor_row("w", "m").unwrap().unwrap().since, 700);
}

#[test]
fn a_binned_monitor_keeps_its_points_until_it_is_purged() {
    let db = Db::in_memory().unwrap();
    db.enable_monitor("w", "m", true, "", 1).unwrap();
    let id = run(&db, Some("m"), 2);
    db.add_point("w", "m", &point(Some(id), 2, "passed"))
        .unwrap();
    db.bin_monitor("w", "m", "id: m\n", "monitors/m.yaml", 10)
        .unwrap();
    assert!(db.enabled_monitors().unwrap().is_empty());
    assert!(db.binned_monitors(9).unwrap().is_empty());
    let row = db.monitor_row("w", "m").unwrap().unwrap();
    assert_eq!(row.removed.as_deref(), Some("id: m\n"));
    assert_eq!(
        db.points("w", "m", &PointFilter::default()).unwrap().len(),
        1
    );

    db.unbin_monitor("w", "m", 20).unwrap();
    // Just restored, so a cleanup still under way must leave it alone.
    db.purge_monitor("w", "m").unwrap();
    assert_eq!(db.enabled_monitors().unwrap().len(), 1);
    db.bin_monitor("w", "m", "id: m\n", "monitors/m.yaml", 30)
        .unwrap();
    assert_eq!(db.binned_monitors(30).unwrap().len(), 1);
    db.purge_monitor("w", "m").unwrap();
    assert_eq!(db.monitor_row("w", "m").unwrap(), None);
    assert!(
        db.points("w", "m", &PointFilter::default())
            .unwrap()
            .is_empty()
    );
    assert!(db.monitor_runs("w", "m", 10).unwrap().is_empty());
}

#[test]
fn points_are_read_newest_first_a_page_at_a_time() {
    let db = Db::in_memory().unwrap();
    for (at, outcome) in (0..).zip(["passed", "failed", "missed", "passed"]) {
        db.add_point("w", "m", &point(None, at, outcome)).unwrap();
    }
    let at = |filter: &PointFilter| -> Vec<i64> {
        let points = db.points("w", "m", filter).unwrap();
        points.into_iter().map(|row| row.point.at).collect()
    };
    let page = PointFilter {
        limit: Some(2),
        ..PointFilter::default()
    };
    assert_eq!(at(&page), [3, 2]);
    let older = PointFilter {
        before: Some(db.points("w", "m", &page).unwrap()[1].id),
        ..page
    };
    assert_eq!(at(&older), [1, 0]);
    let bad = PointFilter {
        outcomes: vec!["failed".into(), "missed".into()],
        from: Some(2),
        ..PointFilter::default()
    };
    assert_eq!(at(&bad), [2]);
    db.prune_points("w", "m", 1, 2).unwrap();
    assert_eq!(at(&PointFilter::default()), [3, 2]);
}

#[test]
fn only_runs_of_the_app_are_closed_when_it_opens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    let open = || Db::open(&path).unwrap();
    let start = |db: &Db, monitor: Option<&str>| {
        let new = NewRun {
            source: "app".into(),
            state: RUNNING.into(),
            config: json!({}),
            items: json!([]),
            monitor: monitor.map(str::to_owned),
            ..NewRun::default()
        };
        db.start_run("w", &new).unwrap()
    };
    let db = open();
    let mine = start(&db, None);
    let watched = start(&db, Some("m"));
    let again = open();
    let state = |id| again.run("w", id).unwrap().unwrap().record.state;
    assert_eq!(state(mine), INTERRUPTED);
    assert_eq!(state(watched), RUNNING);
    assert_eq!(again.interrupt_monitor_runs("w", "m").unwrap(), [watched]);
    assert_eq!(state(watched), INTERRUPTED);

    let before = db.data_version().unwrap();
    again.enable_monitor("w", "m", true, "", 1).unwrap();
    assert_ne!(db.data_version().unwrap(), before);
}
