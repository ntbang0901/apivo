//! What counts as a failure, and how reports say it.

mod support;

use std::time::Duration;

use s1post_testkit::Reply;
use serde_json::json;
use support::{PASS, Place, get};

const REPORTS: &[&str] = &[
    "--report",
    "json=r.json",
    "--report",
    "junit=r.xml",
    "--report",
    "html=r.html",
    "--report",
    "ndjson=r.ndjson",
];

fn run<'a>(more: &[&'a str]) -> Vec<&'a str> {
    [&["run", "c.json"], REPORTS, more].concat()
}

#[test]
fn a_request_a_script_could_not_send_is_a_failure() {
    let place = Place::new();
    let send = "pm.sendRequest('http://127.0.0.1:1/lạc', () => {});";
    let mut item = get("A", "/a", PASS);
    let before = json!({"listen": "prerequest", "script": {"exec": send}});
    item["event"].as_array_mut().unwrap().push(before);
    place.collection(json!([item]));
    let ran = place.s1post(&run(&[])).exits(1);
    assert!(ran.out.contains("Requests  2, 1 failed"), "{}", ran.out);
    assert!(ran.out.contains("127.0.0.1:1"), "{}", ran.out);

    let report = place.read_json("r.json");
    assert_eq!(report["run"]["stats"]["requests"]["total"], 2);
    assert_eq!(report["run"]["stats"]["requests"]["failed"], 1);
    let failure = &report["run"]["failures"][0];
    assert_eq!(failure["error"]["code"], "ECONNREFUSED", "{failure}");
    let junit = place.read("r.xml");
    assert!(junit.contains(r#"errors="1""#), "{junit}");
    assert!(place.read("r.ndjson").contains(r#""sendFailures":[{"#));
}

#[test]
fn failures_are_listed_in_the_order_they_happened() {
    let place = Place::new();
    let mut item = json!({"name": "A", "request": "http://127.0.0.1:1/"});
    item["event"] = json!([
        {"listen": "prerequest", "script": {"exec": "pm.test('trước', () => { throw new Error('một'); }); hỏng();"}},
        {"listen": "test", "script": {"exec": "pm.test('sau', () => { throw new Error('ba'); });"}},
    ]);
    place.collection(json!([item]));
    let ran = place.s1post(&run(&[])).exits(1);
    let summary = ran.out.split("Failures").nth(1).unwrap();
    let report = place.read("r.xml");
    for (text, marks) in [
        (
            summary,
            ["trước", "hỏng is not defined", "Could not send", "sau"],
        ),
        (
            &report,
            [
                r#"name="trước""#,
                "hỏng is not defined",
                "Send request",
                r#"name="sau""#,
            ],
        ),
    ] {
        let at = marks.map(|mark| text.find(mark).unwrap_or_else(|| panic!("{mark}: {text}")));
        assert!(at.is_sorted(), "{at:?}: {text}");
    }
}

#[test]
fn a_run_that_is_cut_off_says_so_in_every_report() {
    let place = Place::new();
    let slow = Reply::text("x").delay(Duration::from_secs(20));
    place.server.reply("/b", slow);
    let items = json!([
        get("A", "/a", PASS),
        get("Chậm", "/b", PASS),
        get("D", "/a", PASS)
    ]);
    place.collection(json!([{"name": "F", "item": items}]));
    place.s1post(&run(&["--timeout", "1s"])).exits(1);

    let reason = r#"the run timed out while "F / Chậm" was still running"#;
    let report = place.read_json("r.json");
    assert_eq!(report["run"]["error"]["message"], reason);
    let junit = place.read("r.xml");
    assert!(
        junit.contains(r#"tests="2" failures="0" errors="1""#),
        "{junit}"
    );
    assert!(junit.contains(&reason.replace('"', "&quot;")), "{junit}");
    let end = place.read("r.ndjson").lines().last().unwrap().to_owned();
    assert!(end.contains(r#""cutOff":"the run timed out"#), "{end}");
    assert!(place.read("r.html").contains("the run timed out while"));
}

#[test]
fn a_reminder_is_in_the_reports_ci_reads() {
    let place = Place::new();
    let mut item = get("A", "/a?x={{chưa_có}}", PASS);
    item["request"]["header"] = json!([{"key": "X", "value": "{{khóa-bí-mật-1}}"}]);
    place.collection(json!([item, get("B", "/b", PASS)]));
    let secret = json!({"key": "s", "value": "khóa-bí-mật-1", "type": "secret"});
    place.file("e.json", json!({"name": "E", "values": [secret]}));
    place.s1post(&run(&["-e", "e.json"])).exits(0);

    let executions = place.read_json("r.json")["run"]["executions"].take();
    let warnings = &executions[0]["warnings"];
    assert_eq!(warnings.as_array().map(Vec::len), Some(1), "{warnings}");
    assert!(warnings[0].as_str().unwrap().contains("chưa_có"));
    assert_eq!(executions[1].get("warnings"), None);
    let junit = place.read("r.xml");
    assert_eq!(junit.matches("<system-out>").count(), 1, "{junit}");
    assert!(
        junit.contains("chưa_có") && !junit.contains("khóa-bí-mật-1"),
        "{junit}"
    );
}
#[test]
fn a_closed_stderr_does_not_change_the_exit_code() {
    let place = Place::new();
    for args in [&["run", "không-có.json"][..], &["run", "--sai"]] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let status = place.command(args).stderr(writer).status().unwrap();
        assert_eq!(status.code(), Some(2), "{args:?}");
    }
}
