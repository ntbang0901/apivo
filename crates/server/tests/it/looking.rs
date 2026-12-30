//! `status`, `doctor`, `logs`, `audit` and `recovery-code`, typed beside a running server.

use std::{path::Path, process::Stdio, time::Duration};

use apivo_server::testing::TestServer;
use serde_json::Value;

use crate::binary::{run, serve, set_up, text};

const PASSWORD: &str = "a sentence long enough to test";

fn typed(data: &Path, args: &[&str]) -> (i32, String) {
    let done = run(data, args, "");
    let said = text(&done.stdout) + &text(&done.stderr);
    (done.status.code().unwrap_or(-1), said)
}

fn json(data: &Path, args: &[&str]) -> Value {
    let done = run(data, args, "");
    let out = text(&done.stdout);
    let first = out.lines().next().unwrap_or_default();
    serde_json::from_str(first).unwrap_or_else(|error| panic!("{error}: {out}"))
}

fn check<'a>(checks: &'a Value, id: &str) -> &'a Value {
    let found = checks
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == id);
    found.unwrap_or_else(|| panic!("no check {id}: {checks}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_is_not_running_is_said_to_be_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    set_up(&data, PASSWORD);
    let status = json(&data, &["status", "--json"]);
    assert_eq!(status["runningFor"], Value::Null);
    assert_eq!(status["people"], 1);
    assert_eq!(status["backups"]["files"], serde_json::json!([]));
    let (code, said) = typed(&data, &["status"]);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("not running") && said.contains("Last backup: none"),
        "{said}"
    );
    let (code, said) = typed(&data, &["doctor"]);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("[!!] no backup was made") && said.contains("To fix: "),
        "{said}"
    );
    assert_eq!(typed(&data, &["backup"]).0, 0);
    let checks = json(&data, &["doctor", "--json"]);
    assert_eq!(check(&checks, "backup")["ok"], true, "{checks}");
}

#[tokio::test(flavor = "multi_thread")]
async fn beside_a_running_server_status_logs_and_audit_answer() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let address = set_up(&data, PASSWORD);
    let _server = serve(&data, address, Stdio::null()).await;
    let mut status = Value::Null;
    for _ in 0..200 {
        status = json(&data, &["status", "--json"]);
        if status["runningFor"].is_number()
            && !status["backups"]["files"].as_array().unwrap().is_empty()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(status["runningFor"].is_number(), "{status}");
    assert_eq!(
        status["backups"]["files"].as_array().unwrap().len(),
        1,
        "one at start"
    );

    let (code, said) = typed(&data, &["logs"]);
    assert!(code == 0 && said.contains("\"listening\""), "{code} {said}");
    let (_, said) = typed(&data, &["logs", "--request", "nothing-like-this"]);
    assert!(said.contains("no matching log line"), "{said}");
    assert_eq!(typed(&data, &["logs", "--since", "soon"]).0, 1);

    let audit = json(&data, &["audit", "--since", "1d", "--json"]);
    assert_eq!(audit[0]["act"], "server.setup", "{audit}");
    assert_eq!(audit[0]["who"], "an");
    let (_, said) = typed(&data, &["audit"]);
    assert!(said.contains("an - server.setup server"), "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_recovery_code_opens_the_backups_made_from_then_on() {
    let server = TestServer::start().await;
    let away = tempfile::tempdir().unwrap();
    let old = away.path().join("old.apivobackup");
    server.back_up(&old).unwrap();
    let (code, said) = typed(server.data(), &["recovery-code"]);
    assert_eq!(code, 0, "{said}");
    let new = said
        .lines()
        .find_map(|line| line.strip_prefix("Recovery code: "))
        .unwrap()
        .to_owned();
    assert_ne!(new, server.recovery);
    let later = away.path().join("later.apivobackup");
    server.back_up(&later).unwrap();
    let check = |file: &Path, code: &str| {
        apivo_server::ops::check::check(file, Some(code))
            .map(drop)
            .is_ok()
    };
    assert!(check(&later, &new) && !check(&later, &server.recovery));
    assert!(check(&old, &server.recovery) && !check(&old, &new));
}
