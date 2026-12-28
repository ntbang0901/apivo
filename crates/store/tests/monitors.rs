//! A monitor is its own file outside the tree, and the file is something users can edit by hand.

mod support;

use std::fs;

use s1post_store::{
    MonitorDoc, RunBodies, RunConfig, Schedule, StoreError, Workspace, read_monitors,
};
use support::Shop;

fn alive(target: &str) -> MonitorDoc {
    MonitorDoc {
        name: "Payments are up".into(),
        targets: vec![target.into()],
        schedule: Schedule {
            cron: "*/5 * * * *".into(),
            timezone: "Asia/Ho_Chi_Minh".into(),
            ..Schedule::default()
        },
        run: RunConfig {
            timeout_ms: 600_000,
            retry_times: 1,
            ..MonitorDoc::default().run
        },
        ..MonitorDoc::default()
    }
}

#[test]
fn the_file_says_what_to_run_and_when() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .save_monitor(None, &alive("01ABC"), None)
        .unwrap();
    let entry = shop.workspace.monitor(&id).unwrap();
    assert_eq!(entry.path.file_name().unwrap(), "payments-are-up.yaml");
    assert_eq!(
        fs::read_to_string(&entry.path).unwrap(),
        format!(
            "id: {id}
name: Payments are up
targets:
- 01ABC
schedule:
  cron: \"*/5 * * * *\"
  timezone: Asia/Ho_Chi_Minh
run:
  retryTimes: 1
  timeoutMs: 600000
  keepVariables: false
  bodies: failed
"
        )
    );
    assert!(shop.workspace.take_change().monitors);
    assert_eq!(
        *Workspace::open(shop.workspace.root()).unwrap().monitors()[0].doc,
        alive("01ABC")
    );
}

#[test]
fn a_hand_written_file_gets_the_monitor_defaults_and_keeps_unknown_keys() {
    let mut shop = Shop::new();
    let dir = shop.workspace.root().join("monitors");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("nightly.yaml"),
        "id: may-1\ntargets: [a]\nrun: { environment: e1 }\nnote: keep this\n",
    )
    .unwrap();
    assert!(shop.workspace.reload().unwrap().monitors);
    let entry = shop.workspace.monitor("may-1").unwrap().clone();
    assert_eq!(entry.problem, None);
    assert_eq!(entry.doc.name, "nightly");
    assert!(!entry.doc.run.keep_variables);
    assert_eq!(entry.doc.run.bodies, RunBodies::Failed);
    assert_eq!(entry.doc.run.environment.as_deref(), Some("e1"));
    assert_eq!(entry.doc.alert, MonitorDoc::default().alert);

    let mut doc = (*entry.doc).clone();
    doc.run.keep_variables = true;
    doc.run.bodies = RunBodies::All;
    shop.workspace
        .save_monitor(Some("may-1"), &doc, None)
        .unwrap();
    let again = Workspace::open(shop.workspace.root()).unwrap();
    let written = &again.monitor("may-1").unwrap().doc;
    assert_eq!(written.run, doc.run);
    assert_eq!(written.extra["note"], "keep this");
}

#[test]
fn a_monitor_file_that_vanishes_after_the_last_read_is_not_an_empty_monitor() {
    let mut shop = Shop::new();
    let dir = shop.workspace.root().join("monitors");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("nightly.yaml");
    fs::write(&path, "id: may-1\nname: Nightly\ntargets: [a]\n").unwrap();
    shop.workspace.reload().unwrap();
    fs::remove_file(&path).unwrap();
    let raw = shop.workspace.raw_monitor("may-1");
    assert!(matches!(raw, Err(StoreError::Conflict { .. })), "{raw:?}");
}

#[test]
fn a_broken_file_still_shows_with_the_place_that_is_wrong() {
    let mut shop = Shop::new();
    let dir = shop.workspace.root().join("monitors");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("hong.yaml"), "id: may-2\ntargets: [a\nname: x\n").unwrap();
    shop.workspace.reload().unwrap();
    let entry = shop.workspace.monitor("may-2").unwrap().clone();
    assert_eq!(entry.doc.name, "hong");
    assert!(entry.problem.unwrap().line.is_some());
    assert!(matches!(
        shop.workspace
            .save_monitor(Some("may-2"), &alive("a"), None),
        Err(StoreError::Broken(_))
    ));
}

#[test]
fn of_two_files_with_one_id_the_first_by_name_keeps_it() {
    let shop = Shop::new();
    let dir = shop.workspace.root().join("monitors");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("nightly 2.yaml"), "id: may-3\ntargets: [b]\n").unwrap();
    fs::write(dir.join("nightly.yaml"), "id: may-3\ntargets: [a]\n").unwrap();
    let found = read_monitors(shop.workspace.root()).unwrap();
    assert_eq!(found[0].id, "may-3");
    assert_eq!(found[0].doc.targets, ["a"]);
    assert_ne!(found[1].id, "may-3");
    assert!(
        found[1]
            .problem
            .as_ref()
            .unwrap()
            .message
            .contains("nightly.yaml")
    );
}

/// The app and a command in a terminal are two processes, each holding its own `Workspace`.
#[test]
fn monitors_of_one_name_made_at_the_same_time_each_keep_their_file() {
    let shop = Shop::new();
    let root = shop.workspace.root().to_owned();
    let start = std::sync::Barrier::new(12);
    let made: Vec<String> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..12)
            .map(|number| {
                let (root, start) = (&root, &start);
                scope.spawn(move || {
                    let mut own = Workspace::open(root.clone()).unwrap();
                    start.wait();
                    own.save_monitor(None, &alive(&number.to_string()), None)
                        .unwrap()
                })
            })
            .collect();
        all.into_iter().map(|one| one.join().unwrap()).collect()
    });
    let found = read_monitors(&root).unwrap();
    assert_eq!(found.len(), 12);
    for id in made {
        let kept = found.iter().find(|entry| entry.id == id).unwrap();
        assert_eq!(kept.doc.name, "Payments are up");
    }
}

#[test]
fn a_file_changed_outside_is_not_overwritten() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .save_monitor(None, &alive("a"), None)
        .unwrap();
    let entry = shop.workspace.monitor(&id).unwrap().clone();
    let text = fs::read_to_string(&entry.path).unwrap();
    fs::write(&entry.path, format!("{text}description: someone else's\n")).unwrap();
    let saved = shop
        .workspace
        .save_monitor(Some(&id), &alive("b"), Some(&entry.revision));
    assert!(matches!(saved, Err(StoreError::Conflict { .. })));
    shop.workspace.reload().unwrap();
    let stale = shop
        .workspace
        .save_monitor(Some(&id), &alive("b"), Some(&entry.revision));
    assert!(matches!(stale, Err(StoreError::Conflict { .. })));
}

#[test]
fn a_renamed_monitor_moves_its_file_and_a_taken_one_comes_back() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .save_monitor(None, &alive("a"), None)
        .unwrap();
    let mut doc = alive("a");
    doc.name = "Orders".into();
    shop.workspace.save_monitor(Some(&id), &doc, None).unwrap();
    let path = shop.workspace.monitor(&id).unwrap().path.clone();
    assert_eq!(path.file_name().unwrap(), "orders.yaml");
    assert_eq!(shop.workspace.monitors().len(), 1);

    let written = fs::read_to_string(&path).unwrap();
    let (text, place) = shop.workspace.take_monitor(&id).unwrap();
    assert_eq!(text, written);
    assert!(shop.workspace.monitors().is_empty());
    shop.workspace.put_monitor(&text, &place).unwrap();
    assert_eq!(*shop.workspace.monitor(&id).unwrap().doc, doc);
}

#[test]
fn the_folder_of_monitors_belongs_to_the_app() {
    let mut shop = Shop::new();
    shop.workspace
        .save_monitor(None, &alive("a"), None)
        .unwrap();
    let own = Workspace::own_paths(shop.workspace.root());
    assert!(own.contains(&shop.workspace.root().join("monitors")));
}
