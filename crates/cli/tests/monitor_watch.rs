//! `monitor watch` keeps the schedules in an open window, for machines not running the app.
#![cfg(unix)]

mod support;

use std::{
    io::{BufRead as _, BufReader, Read as _},
    process::{Command, Stdio},
    sync::{Arc, mpsc},
    time::Duration,
};

use s1post_local::{DATABASE, Db, FileKey, now};
use support::{
    Place,
    monitors::{command, workspace},
};

/// Runs `watch`, reads up to the line containing `wanted`, then presses Ctrl-C. Returns every line and the exit code.
fn watch_until(place: &Place, args: &[&str], wanted: &str) -> (String, i32) {
    watch_through(place, args, "", wanted, || {})
}

/// Like [`watch_until`], but does `then` once the line containing `first` shows up.
fn watch_through(
    place: &Place,
    args: &[&str],
    first: &str,
    wanted: &str,
    then: impl FnOnce(),
) -> (String, i32) {
    let mut watch = place.command(&["monitor", "watch"]);
    let mut child = watch
        .args(args)
        .current_dir(place.path("kho"))
        .env("S1POST_DATA", place.path("data"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (said, lines) = mpsc::channel();
    let out = BufReader::new(child.stdout.take().unwrap());
    std::thread::spawn(move || {
        for line in out.lines().map_while(Result::ok) {
            if said.send(line).is_err() {
                return;
            }
        }
    });
    let mut printed = String::new();
    let mut then = Some(then);
    while !printed.contains(wanted) {
        let Ok(line) = lines.recv_timeout(Duration::from_secs(30)) else {
            child.kill().unwrap();
            let mut error = String::new();
            let _ = child.stderr.take().unwrap().read_to_string(&mut error);
            panic!("{wanted:?} not found:\n{printed}\n{error}");
        };
        printed.push_str(&line);
        printed.push('\n');
        if printed.contains(first) {
            then.take().into_iter().for_each(|then| then());
        }
    }
    let stop = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status();
    assert!(stop.unwrap().success());
    let code = child.wait().unwrap().code().unwrap_or(-1);
    (printed, code)
}

#[test]
fn watch_runs_what_is_due_and_says_how_each_run_went() {
    let place = workspace();
    let data = place.path("data");
    let ran = |args: &[&str]| {
        let mut command = place.command(&["monitor"]);
        command
            .args(args)
            .current_dir(place.path("kho"))
            .env("S1POST_DATA", &data);
        assert!(command.output().unwrap().status.success(), "{args:?}");
    };
    ran(&[
        "create",
        "--collection",
        "c1",
        "--schedule",
        "* * * * *",
        "--no-run-now",
    ]);
    // Move the last handled instant back a minute so exactly one run is due, without waiting a minute.
    let db = Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
    let row = db.enabled_monitors().unwrap().remove(0);
    db.rewind_slot(&row.workspace, &row.monitor, now() - 60_000)
        .unwrap();

    let (printed, code) = watch_until(&place, &[], "Đơn hàng: passed");

    assert!(
        printed.contains("Keeping the schedules of 1 monitor"),
        "{printed}"
    );
    assert!(printed.contains("Đơn hàng: passed"), "{printed}");
    assert_eq!(code, 130);
    assert_eq!(place.server.requests().len(), 2);
}

/// Edits while `watch` is keeping the schedules, as when pulling from Git.
#[test]
fn watch_runs_what_is_on_disk_now_not_what_it_read_when_it_started() {
    let place = workspace();
    let data = place.path("data");
    let create = || {
        let mut command = place.command(&["monitor", "create", "--collection", "c1"]);
        command
            .args([
                "--name",
                "Mới thêm",
                "--schedule",
                "* * * * *",
                "--no-run-now",
            ])
            .current_dir(place.path("kho"))
            .env("S1POST_DATA", &data);
        assert!(command.output().unwrap().status.success());
        let db =
            Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
        let row = db.enabled_monitors().unwrap().remove(0);
        let request = place.path("kho/collections/don-hang/r1.yaml");
        let text = std::fs::read_to_string(&request).unwrap();
        std::fs::write(&request, text.replace("/r1'", "/ban-moi'")).unwrap();
        db.rewind_slot(&row.workspace, &row.monitor, now() - 60_000)
            .unwrap();
    };
    let (printed, _) = watch_through(&place, &[], "No monitor is active yet", "passed", create);
    assert!(printed.contains("Mới thêm: passed"), "{printed}");
    let asked = place.server.requests();
    assert_eq!(asked[0].target(), "/ban-moi");
}

#[test]
fn watch_takes_the_monitors_that_are_off_only_when_asked_to() {
    let place = workspace();
    let create = [
        "create",
        "--collection",
        "c1",
        "--schedule",
        "0 0 1 1 *",
        "--disabled",
        "--no-run-now",
    ];
    // The data of `watch_until` lives elsewhere, like a machine that just pulled and activated nothing.
    command(&place, &create).exits(0);

    let (without, _) = watch_until(&place, &[], "monitor");
    assert!(without.contains("No monitor is active yet"), "{without}");
    let (all, _) = watch_until(&place, &["--all"], "monitor");
    assert!(all.contains("Keeping the schedules of 1 monitor"), "{all}");
}
