#![cfg(unix)]

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[test]
fn ctrl_c_stops_it_while_something_is_still_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let mut bridge = Command::new(env!("CARGO_BIN_EXE_s1post-bridge"))
        .arg("--data")
        .arg(dir.path().join("data"))
        .args(["--port", "0", "--stop-with-stdin"])
        .env("HOME", dir.path())
        // Left open: the stdin reader waits forever, like a write to a stuck terminal.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut url = String::new();
    BufReader::new(bridge.stdout.take().unwrap())
        .read_line(&mut url)
        .unwrap();
    let sent = Command::new("kill")
        .args(["-INT", &bridge.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());

    let give_up = Instant::now() + Duration::from_secs(20);
    let stopped = loop {
        if bridge.try_wait().unwrap().is_some() {
            break true;
        }
        if Instant::now() > give_up {
            bridge.kill().unwrap();
            bridge.wait().unwrap();
            break false;
        }
        thread::sleep(Duration::from_millis(50));
    };
    assert!(stopped, "the core is still running after Ctrl C");
}
