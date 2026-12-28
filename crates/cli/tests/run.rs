//! `s1post run` from the typed command to the exit code.

mod support;

use std::{
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{FAIL, PASS, Place, get};

#[test]
fn a_run_that_passes_ends_with_zero() {
    let place = Place::with(json!({"/a": {"status": 200, "body": "xin chào"}}));
    place.collection(json!([{"name": "F", "item": [get("A", "/a", PASS)]}]));
    let ran = place.s1post(&["run", "c.json"]).exits(0);
    assert_eq!(ran.err, "");
    let lines: Vec<_> = ran.out.lines().collect();
    assert_eq!(lines[0], "C · 1 request");
    assert_eq!(lines[2], "▸ F / A");
    assert!(
        lines[3].starts_with(&format!("  GET {} · 200 OK · ", place.server.url("/a"))),
        "{lines:?}"
    );
    assert_eq!(lines[4], "  ✓ được");
    assert!(lines[6].starts_with("PASSED · 1 iteration · "), "{lines:?}");
    assert!(!ran.out.contains('\x1b'));
}

#[test]
fn a_failure_ends_with_one_unless_told_otherwise() {
    let place = Place::new();
    let broken = [
        get("A", "/a", FAIL),
        get("A", "/a", "không_có();"),
        json!({"name": "A", "request": "http://127.0.0.1:1/"}),
    ];
    for item in broken {
        place.collection(json!([item]));
        let ran = place.s1post(&["run", "c.json"]).exits(1);
        assert!(ran.out.contains("FAILED"), "{}", ran.out);
        place.s1post(&["run", "c.json", "-x"]).exits(0);
    }
    // An HTTP error status alone does not fail the run.
    let place = Place::with(json!({"/a": {"status": 500}}));
    place.collection(json!([get("A", "/a", PASS)]));
    place.s1post(&["run", "c.json"]).exits(0);
}

#[test]
fn a_mistake_ends_with_two_before_anything_is_sent() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    place.file("hỏng.json", "{");
    place.file("rỗng.csv", "a,b\n");
    let cases: &[(&[&str], &str)] = &[
        (
            &["run", "gõ-sai.json"],
            "cannot read gõ-sai.json: no such file",
        ),
        (
            &["run", "hỏng.json"],
            "hỏng.json: the file is not valid JSON",
        ),
        (
            &["run", "c.json", "-e", "x.json"],
            "cannot read x.json: no such file",
        ),
        (
            &["run", "c.json", "-d", "rỗng.csv"],
            "rỗng.csv: the file has no data rows",
        ),
        (
            &["run", "c.json", "--folder", "B"],
            "c.json: no folder or request is named \"B\"",
        ),
        (
            &["run", "c.json", "--report", "json=c.json/x"],
            "cannot write c.json/x",
        ),
        (
            &["run", "c.json", "--export-environment", "c.json/x"],
            "cannot write c.json/x",
        ),
        (
            &["run", "c.json", "--working-dir", "không"],
            "folder không not found",
        ),
        (
            &["run", "c.json", "c.json", "--export-collection", "x"],
            "--export-collection only works when running one collection",
        ),
        (
            &["run", "c.json", "--fodler", "B"],
            "unknown option --fodler, did you mean --folder?",
        ),
        (
            &["run", "c.json", "--proxy", "ftp://a"],
            "the proxy address uses ftp://",
        ),
    ];
    for (args, reason) in cases {
        let ran = place.s1post(args).exits(2);
        assert!(
            ran.err.starts_with(&format!("Error: {reason}")),
            "{args:?}: {}",
            ran.err
        );
        assert_eq!(ran.out, "", "{args:?}");
    }
    assert_eq!(place.server.trail(), "");
}

#[test]
fn variables_come_from_files_flags_and_the_allowed_environment() {
    let place = Place::new();
    place.collection(json!([get(
        "A",
        "/{{a}}/{{b}}/{{c}}/{{g}}/{{env:K}}/{{env:S}}",
        PASS
    )]));
    let scope = |values: Value| json!({"name": "E", "values": values});
    place.file(
        "1.json",
        scope(json!([{"key": "a", "value": "a1"}, {"key": "b", "value": "b1"}])),
    );
    place.file(
        "2.json",
        scope(json!([{"key": "b", "value": "b2"}, {"key": "c", "value": "c2"}])),
    );
    place.file(
        "g.json",
        scope(json!([{"key": "g", "value": "g1"}, {"key": "c", "value": "thua"}])),
    );
    place.file(".env", "K=k1\n");
    let args = [
        "run",
        "c.json",
        "-e",
        "1.json",
        "-e",
        "2.json",
        "-g",
        "g.json",
        "--env-var",
        "c=c3",
        "--env-file",
        ".env",
    ];
    let run = |more: &[&str]| {
        let mut command = place.command(&[&args[..], more].concat());
        command.env("K", "thua").env("S", "s1");
        assert!(command.output().unwrap().status.success());
        place.server.requests().last().unwrap().target().to_owned()
    };
    assert_eq!(
        run(&["--global-var", "g=g2"]),
        "/a1/b2/c3/g2/k1/%7B%7Benv:S%7D%7D"
    );
    assert_eq!(run(&["--system-env"]), "/a1/b2/c3/g1/k1/s1");
}

#[test]
fn each_row_of_the_data_file_is_a_round() {
    let place = Place::new();
    place.collection(json!([get("A", "/{{x}}", PASS), get("B", "/b", PASS)]));
    place.file("d.csv", "x\n1\n2\n");
    let ran = place.s1post(&["run", "c.json", "-d", "d.csv"]).exits(0);
    assert_eq!(place.server.trail(), "/1 /b /2 /b");
    assert!(
        ran.out.contains("C · 2 requests · 2 iterations") && ran.out.contains("▸ A · iteration 2"),
        "{}",
        ran.out
    );
    place
        .s1post(&["run", "c.json", "-d", "d.csv", "-n", "3", "-i", "A"])
        .exits(0);
    assert!(
        place.server.trail().ends_with("/b /1 /2 /2"),
        "{}",
        place.server.trail()
    );
}

#[test]
fn what_scripts_change_can_be_saved_and_used_again() {
    let place =
        Place::with(json!({"/a": {"status": 200, "headers": [["Set-Cookie", "s=1; Path=/"]]}}));
    let source = "pm.environment.set('e', 'mới'); pm.globals.set('g', 1); pm.collectionVariables.set('c', true);";
    place.collection(json!([get("A", "/a", source)]));
    place.file("e.json", json!({"id": "id1", "name": "dev", "values": [{"key": "e", "value": "cũ", "enabled": true, "description": "mô tả"}]}));
    place
        .s1post(&[
            "run",
            "c.json",
            "-e",
            "e.json",
            "--export-environment",
            "out/e.json",
            "--export-globals",
            "out/g.json",
            "--export-collection",
            "out/c.json",
            "--export-cookie-jar",
            "out/jar.json",
        ])
        .exits(0);
    let environment = place.read_json("out/e.json");
    assert_eq!(
        (&environment["id"], &environment["name"]),
        (&json!("id1"), &json!("dev"))
    );
    assert_eq!(environment["values"][0]["value"], "mới");
    assert_eq!(environment["values"][0]["description"], "mô tả");
    assert_eq!(place.read_json("out/g.json")["values"][0]["key"], "g");
    let collection = place.read_json("out/c.json");
    let variable = collection["variable"].as_array().unwrap();
    assert!(
        variable
            .iter()
            .any(|v| v["key"] == "c" && v["value"] == true),
        "{variable:?}"
    );

    place.collection(json!([get("B", "/{{e}}/{{g}}", PASS)]));
    let again = [
        "run",
        "c.json",
        "-e",
        "out/e.json",
        "-g",
        "out/g.json",
        "--cookie-jar",
        "out/jar.json",
    ];
    place.s1post(&again).exits(0);
    let last = place.server.requests().pop().unwrap();
    assert_eq!(last.target(), "/m%E1%BB%9Bi/1");
    assert_eq!(last.header("cookie"), Some("s=1"));
}

#[test]
fn a_cookie_file_may_be_missing_the_first_time_it_is_kept() {
    let place =
        Place::with(json!({"/a": {"status": 200, "headers": [["Set-Cookie", "s=1; Path=/"]]}}));
    place.collection(json!([get("A", "/a", PASS)]));
    let keep = [
        "run",
        "c.json",
        "--cookie-jar",
        "jar",
        "--export-cookie-jar",
        "jar",
    ];
    place.s1post(&keep).exits(0);
    place.s1post(&keep).exits(0);
    assert_eq!(place.server.requests()[1].header("cookie"), Some("s=1"));
    place.file("rỗng", "");
    place
        .s1post(&["run", "c.json", "--cookie-jar", "rỗng"])
        .exits(0);
    let ran = place
        .s1post(&["run", "c.json", "--cookie-jar", "khác"])
        .exits(2);
    assert!(ran.err.contains("cannot read khác"), "{}", ran.err);
}

#[test]
fn every_kind_of_report_is_written_where_the_user_is_told() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", FAIL)]));
    let ran = place
        .s1post(&["run", "c.json", "-r", "cli,json,junit,html,har,ndjson"])
        .exits(1);
    let written: Vec<_> = ran
        .out
        .lines()
        .filter_map(|line| line.strip_prefix("  s1post-reports/"))
        .collect();
    let kinds: Vec<_> = written
        .iter()
        .map(|name| name.rsplit('.').next().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["json", "xml", "html", "har", "ndjson"],
        "{}",
        ran.out
    );
    for name in written {
        assert!(name.starts_with("C-20"), "{name}");
        // HAR only holds the exchanges, no tests.
        let expected = if name.ends_with(".har") {
            "/a\""
        } else {
            "sai"
        };
        assert!(
            place
                .read(&format!("s1post-reports/{name}"))
                .contains(expected),
            "{name}"
        );
    }
}

#[test]
fn a_report_on_stdout_is_alone_there() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    let ran = place
        .s1post(&["run", "c.json", "--report", "json=-"])
        .exits(0);
    assert_eq!(ran.json()["run"]["stats"]["assertions"]["total"], 1);
    assert!(ran.err.contains("✓ được"), "{}", ran.err);

    let ran = place
        .s1post(&["run", "c.json", "-r", "ndjson", "--report", "ndjson=-"])
        .exits(0);
    let last: Value = serde_json::from_str(ran.out.lines().last().unwrap()).unwrap();
    assert_eq!(
        (&last["type"], &last["end"]),
        (&json!("end"), &json!("completed"))
    );
    assert_eq!(ran.err, "");
}

#[test]
fn collections_run_in_turn_and_pass_variables_on() {
    let place = Place::new();
    place.named(
        "1.json",
        "Một",
        json!([get(
            "A",
            "/a",
            "pm.environment.set('x', 'từ một'.length); pm.collectionVariables.set('riêng', 1);"
        )]),
    );
    place.named("2.json", "Hai", json!([get("B", "/{{x}}/{{riêng}}", FAIL)]));
    let ran = place
        .s1post(&[
            "run",
            "1.json",
            "2.json",
            "--report",
            "json=r.json",
            "--export-environment",
            "e.json",
        ])
        .exits(1);
    assert_eq!(place.server.trail(), "/a /6/%7B%7Bri%C3%AAng%7D%7D");
    assert_eq!(
        place.read_json("r.json")["collection"]["info"]["name"],
        "Một"
    );
    assert_eq!(
        place.read_json("r-2.json")["collection"]["info"]["name"],
        "Hai"
    );
    assert_eq!(place.read_json("e.json")["values"][0]["value"], 6);
    assert!(
        ran.out.contains("2 collections, 1 passed, 1 failed"),
        "{}",
        ran.out
    );
}

#[test]
fn stopping_early_leaves_the_other_collections_alone() {
    let place = Place::new();
    place.named(
        "1.json",
        "Một",
        json!([get("A", "/a", FAIL), get("B", "/b", PASS)]),
    );
    place.named("2.json", "Hai", json!([get("C", "/c", PASS)]));
    let ran = place
        .s1post(&["run", "1.json", "2.json", "--bail"])
        .exits(1);
    assert_eq!(place.server.trail(), "/a");
    assert!(
        ran.out.contains("stopped at the first failure") && ran.out.contains("Not run: Hai"),
        "{}",
        ran.out
    );
}

#[test]
fn the_time_limit_covers_every_collection() {
    let place = Place::new();
    place
        .server
        .reply("/a", Reply::text("x").delay(Duration::from_millis(250)));
    place
        .server
        .reply("/b", Reply::text("x").delay(Duration::from_secs(10)));
    place.named("1.json", "Một", json!([get("A", "/a", PASS)]));
    place.named("2.json", "Hai", json!([get("B", "/b", PASS)]));
    let clock = Instant::now();
    let ran = place
        .s1post(&["run", "1.json", "2.json", "--timeout", "700ms"])
        .exits(1);
    assert!(
        clock.elapsed() < Duration::from_secs(5),
        "{:?}",
        clock.elapsed()
    );
    assert_eq!(place.server.trail(), "/a /b");
    assert!(
        ran.out.contains("stopped because time ran out"),
        "{}",
        ran.out
    );
}

#[test]
fn silent_prints_nothing_but_still_fails() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", FAIL)]));
    let ran = place
        .s1post(&["run", "c.json", "--silent", "--report", "junit=r.xml"])
        .exits(1);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), ("", ""));
    assert!(place.read("r.xml").contains("<failure"));
}

#[test]
fn secrets_stay_out_of_the_screen_and_the_reports() {
    let place = Place::new();
    let source = "console.log('token', pm.environment.get('token'), pm.environment.get('mã'));
        pm.test(pm.environment.get('token'), () => { throw new Error(pm.environment.get('mã')); });";
    let mut item = get("A", "/a?t={{token}}", source);
    item["request"]["header"] = json!([{"key": "X", "value": "{{mã}} {{env:API_KEY}}"}]);
    place.collection(json!([item]));
    place.file(
        "e.json",
        json!({"name": "E", "values": [{"key": "mã", "value": "bí-mật-1", "type": "secret"}]}),
    );
    place.file(".env", "API_KEY=bí-mật-3\n");
    let args = [
        "run",
        "c.json",
        "-e",
        "e.json",
        "--env-var",
        "token=bí-mật-2",
        "--env-file",
        ".env",
        "--verbose",
        "--report",
        "json=r.json",
        "--report",
        "junit=r.xml",
        "--report",
        "html=r.html",
        "--report",
        "har=r.har",
        "--report",
        "ndjson=r.ndjson",
    ];
    let ran = place.s1post(&args).exits(1);
    let sent = &place.server.requests()[0];
    assert_eq!(sent.header("x"), Some("bí-mật-1 bí-mật-3"));
    for name in ["r.json", "r.xml", "r.html", "r.har", "r.ndjson"] {
        let text = place.read(name);
        assert!(
            !text.contains("bí-mật") && !text.contains("b%C3%AD-m%E1%BA%ADt"),
            "{name}: {text}"
        );
        assert!(text.contains("****"), "{name}");
    }
    assert!(
        !ran.out.contains("bí-mật") && ran.out.contains("****"),
        "{}",
        ran.out
    );

    let ran = place
        .s1post(&[&args[..], &["--show-secrets"]].concat())
        .exits(1);
    assert!(ran.out.contains("token bí-mật-2 bí-mật-1"), "{}", ran.out);
}

#[test]
fn secrets_typed_straight_into_a_request_stay_out_too() {
    let answer = r#"{"access_token": "trả-về-1", "user": "an"}"#;
    let headers = [["Location", "/x?token=chuyển-1"]];
    let place = Place::with(json!({"/a": {"status": 200, "body": answer, "headers": headers}}));
    let post = |name: &str, url: &str, body: Value| {
        json!({
            "name": name,
            "request": {"method": "POST", "url": url, "body": body},
            "event": [{"listen": "test", "script": {"exec": "console.log(pm.response.json());"}}],
        })
    };
    let pairs = json!([{"key": "password", "value": "gõ-form-1"}, {"key": "b", "value": "thường"}]);
    let mut key_in_query = get("D", "/a", PASS);
    key_in_query["request"]["auth"] = json!({"type": "apikey", "apikey": [
        {"key": "key", "value": "mã"}, {"key": "value", "value": "{{khóa}}"}, {"key": "in", "value": "query"}
    ]});
    place.collection(json!([
        post(
            "A",
            "{{base}}/a?api_key=gõ-url-1",
            json!({"mode": "raw", "raw": "{\"password\": \"gõ-json-1\"}"})
        ),
        post(
            "B",
            "{{base}}/a",
            json!({"mode": "urlencoded", "urlencoded": pairs})
        ),
        post(
            "C",
            "{{base}}/a",
            json!({"mode": "formdata", "formdata": pairs})
        ),
        key_in_query,
    ]));
    let ran = place
        .s1post(&[
            "run",
            "c.json",
            "--verbose",
            "--env-var",
            "khóa=đăng-nhập-1",
            "--report",
            "json=r.json",
            "--report",
            "junit=r.xml",
            "--report",
            "html=r.html",
            "--report",
            "har=r.har",
            "--report",
            "ndjson=r.ndjson",
        ])
        .exits(0);
    let sent = place.server.requests();
    assert_eq!(sent[0].text(), r#"{"password": "gõ-json-1"}"#);
    assert!(sent[2].text().contains("gõ-form-1"));
    let mut shown = vec![("screen", ran.out)];
    shown.extend(
        ["r.json", "r.xml", "r.html", "r.har", "r.ndjson"].map(|name| (name, place.read(name))),
    );
    for (name, text) in shown {
        for secret in [
            "gõ-url",
            "gõ-json",
            "gõ-form",
            "đăng-nhập",
            "trả-về",
            "chuyển-1",
        ] {
            let encoded: String = url::form_urlencoded::byte_serialize(secret.as_bytes()).collect();
            // The JSON report writes bodies as number arrays.
            let bytes: Vec<_> = secret.bytes().map(|byte| byte.to_string()).collect();
            for form in [secret.to_owned(), encoded, bytes.join(",")] {
                assert!(!text.contains(&form), "{name} still has {secret}: {text}");
            }
        }
        assert!(
            name == "r.xml" || text.contains("thường"),
            "{name} masked a plain field too"
        );
    }
}

#[test]
fn files_come_from_the_working_folder_only() {
    let place = Place::new();
    std::fs::create_dir(place.path("trong")).unwrap();
    place.file("ngoài.txt", "ngoài");
    place.file("trong/a.txt", "trong");
    let upload = |src: &str| json!([{"name": "A", "request": {"method": "POST", "url": "{{base}}/a", "body": {"mode": "file", "file": {"src": src}}}}]);
    let last = || place.server.requests().last().map(|request| request.text());
    place.collection(upload("a.txt"));
    place
        .s1post(&["run", "c.json", "--working-dir", "trong"])
        .exits(0);
    assert_eq!(last().as_deref(), Some("trong"));

    place.collection(upload("../ngoài.txt"));
    let ran = place
        .s1post(&["run", "c.json", "--working-dir", "trong"])
        .exits(1);
    assert!(
        ran.out.contains("is outside the working directory"),
        "{}",
        ran.out
    );
    assert_eq!(place.server.requests().len(), 1);
    place
        .s1post(&[
            "run",
            "c.json",
            "--working-dir",
            "trong",
            "--allow-outside-files",
        ])
        .exits(0);
    assert_eq!(last().as_deref(), Some("ngoài"));
}

#[test]
fn collections_and_variables_can_be_urls() {
    let place = Place::new();
    let files = Server::start();
    place.collection(json!([get("A", "/{{x}}", PASS)]));
    files.reply("/c.json", Reply::text(place.read("c.json")));
    files.reply(
        "/e.json",
        Reply::json(&json!({"name": "E", "values": [{"key": "x", "value": "1"}]})),
    );
    place
        .s1post(&["run", &files.url("/c.json"), "-e", &files.url("/e.json")])
        .exits(0);
    assert_eq!(place.server.trail(), "/1");
    let ran = place
        .s1post(&[
            "run",
            &files.url("/c.json").replace(&files.host(), "127.0.0.1:1"),
        ])
        .exits(2);
    assert!(
        ran.err
            .starts_with("Error: cannot read http://127.0.0.1:1/c.json: "),
        "{}",
        ran.err
    );
}

#[test]
fn colour_is_for_terminals_unless_asked_for() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    let ran = place
        .s1post(&["run", "c.json", "--color", "on", "--disable-unicode"])
        .exits(0);
    assert!(ran.out.contains("\x1b[32mOK\x1b[0m được"), "{}", ran.out);
    assert!(
        !ran.out.contains('▸') && !ran.out.contains('✓'),
        "{}",
        ran.out
    );
}

#[test]
fn a_dry_run_shows_the_request_and_sends_nothing() {
    let place = Place::new();
    place.collection(json!([get("A", "/a?b=1", PASS)]));
    let ran = place.s1post(&["run", "c.json", "--dry-run"]).exits(0);
    assert_eq!(place.server.trail(), "");
    assert!(ran.out.contains("> GET /a?b=1 HTTP/1.1"), "{}", ran.out);
    assert!(
        ran.out.contains("NOTHING SENT") && !ran.out.contains("PASSED"),
        "{}",
        ran.out
    );
}

#[test]
fn a_host_name_can_be_pointed_at_this_machine() {
    let place = Place::new();
    let port = place.server.host().split(':').nth(1).unwrap().to_owned();
    place.file("c.json", json!({"info": {"name": "C"}, "item": [{"name": "A", "request": format!("http://api.test:{port}/a")}]}));
    place
        .s1post(&[
            "run",
            "c.json",
            "--resolve",
            &format!("api.test:{port}:127.0.0.1"),
        ])
        .exits(0);
    assert_eq!(
        place.server.requests()[0].header("host"),
        Some(format!("api.test:{port}").as_str())
    );
}

#[test]
fn checking_a_path_leaves_nothing_behind() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    place.file("cũ.json", "giữ nguyên");
    let args = [
        "run",
        "c.json",
        "--export-environment",
        "cũ.json",
        "--export-globals",
        "mới.json",
        "--export-cookie-jar",
        "c.json/x",
    ];
    place.s1post(&args).exits(2);
    assert_eq!(place.read("cũ.json"), "giữ nguyên");
    assert!(!place.path("mới.json").exists());
}

#[test]
fn network_flags_reach_the_request() {
    let place = Place::with(json!({
        "/di": {"status": 302, "headers": [["Location", "/toi"], ["Set-Cookie", "s=1; Path=/"]]},
        "/toi": {"status": 200},
    }));
    let run = |url: &str, flags: &[&str]| {
        place.collection(json!([{"name": "A", "request": url}]));
        let before = place.server.requests().len();
        let ran = place.s1post(&[&["run", "c.json"], flags].concat());
        (ran.code, place.server.requests().split_off(before))
    };
    let (code, sent) = run("{{base}}/di", &["--request-id-header", "X-Id"]);
    assert_eq!((code, sent.len()), (0, 2));
    assert!(sent[0].header("x-id").is_some_and(|id| id.len() == 36));
    assert_eq!(sent[1].header("cookie"), Some("s=1"));
    assert_eq!(
        run("{{base}}/di", &["--no-cookies"]).1[1].header("cookie"),
        None
    );
    assert_eq!(run("{{base}}/di", &["--ignore-redirects"]).1.len(), 1);
    assert_eq!(
        run("{{base}}/{{không}}", &["--require-variables"]).1.len(),
        0
    );
    assert_eq!(run("{{base}}/{{không}}", &[]).1.len(), 1);
    assert_eq!(
        run(
            "http://127.0.0.1:1",
            &["--retry", "2", "--retry-delay", "0"]
        )
        .0,
        1
    );
    assert_eq!(run("{{base}}/a", &["--max-header-size", "10B"]).0, 1);
    place
        .server
        .reply("/cham", Reply::text("x").delay(Duration::from_secs(5)));
    let clock = Instant::now();
    assert_eq!(run("{{base}}/cham", &["--timeout-request", "100ms"]).0, 1);
    assert!(clock.elapsed() < Duration::from_secs(3));
}

#[test]
fn aws_keys_come_from_the_chosen_profile() {
    let place = Place::new();
    std::fs::create_dir(place.path(".aws")).unwrap();
    let keys = |id: &str| format!("aws_access_key_id = {id}\naws_secret_access_key = bí-mật-aws\n");
    let profiles = format!("[default]\n{}[khác]\n{}", keys("AKMOT"), keys("AKHAI"));
    place.file(".aws/credentials", profiles);
    let blank = json!({"region": "us-east-1", "service": "s3"});
    let named =
        json!({"region": "us-east-1", "service": "s3", "profile": "khác", "accessKey": "AKCU"});
    for (params, flags, id) in [
        (&blank, &["--aws-profile"][..], "AKMOT"),
        (&blank, &["--aws-profile", "khác"], "AKHAI"),
        (&named, &[], "AKHAI"),
        (&named, &["--aws-profile", "default"], "AKMOT"),
    ] {
        let auth = json!({"type": "awsv4", "awsv4": params});
        place.collection(json!([{"name": "A", "request": {"url": "{{base}}/a", "auth": auth}}]));
        place.s1post(&[&["run", "c.json"], flags].concat()).exits(0);
        let signed = place.server.requests().pop().unwrap();
        let header = signed.header("authorization").unwrap();
        assert!(header.contains(&format!("Credential={id}/")), "{header}");
    }
}

#[test]
fn an_answer_over_the_limit_is_a_failure() {
    let place = Place::with(json!({"/a": {"status": 200, "body": "x".repeat(3000)}}));
    place.collection(json!([get("A", "/a", PASS)]));
    let ran = place
        .s1post(&["run", "c.json", "--max-response-size", "2KB"])
        .exits(1);
    assert!(ran.out.contains("Incomplete response"), "{}", ran.out);
    place
        .s1post(&["run", "c.json", "--max-response-size", "3KB"])
        .exits(0);
}

#[test]
fn a_signal_stops_the_run_and_still_saves_what_was_done() {
    for (signal, code) in [("-INT", 130), ("-TERM", 143)] {
        stop_with(signal, code);
    }
}

fn stop_with(signal: &str, code: i32) {
    let place = Place::new();
    place
        .server
        .reply("/b", Reply::text("x").delay(Duration::from_secs(20)));
    place.collection(json!([
        get("A", "/a", "pm.environment.set('x', 1);"),
        get("B", "/b", PASS)
    ]));
    let args = [
        "run",
        "c.json",
        "--report",
        "json=r.json",
        "--export-environment",
        "e.json",
    ];
    let child = place
        .command(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let clock = Instant::now();
    while place.server.requests().len() < 2 {
        assert!(
            clock.elapsed() < Duration::from_secs(20),
            "the second request never arrived"
        );
        thread::sleep(Duration::from_millis(10));
    }
    let id = child.id().to_string();
    assert!(
        Command::new("/bin/kill")
            .args([signal, &id])
            .status()
            .unwrap()
            .success()
    );
    let ran = support::Ran::from(child.wait_with_output().unwrap()).exits(code);
    assert!(clock.elapsed() < Duration::from_secs(15));
    assert!(ran.out.contains("stopped midway"), "{}", ran.out);
    assert_eq!(place.read_json("e.json")["values"][0]["value"], 1);
    assert_eq!(
        place.read_json("r.json")["run"]["executions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_json_report_tells_requests_with_one_id_apart() {
    let place = Place::new();
    let twin = |name: &str, path: &str| {
        let mut item = get(name, path, FAIL);
        item["id"] = "x".into();
        item["event"][0]["script"]["name"] = "chung".into();
        item
    };
    place.collection(json!([twin("A", "/a"), twin("B", "/b")]));
    place
        .s1post(&["run", "c.json", "--report", "json=r.json"])
        .exits(1);
    let run = place.read_json("r.json")["run"].take();
    for (index, name) in ["A", "B"].into_iter().enumerate() {
        assert_eq!(run["executions"][index]["item"]["name"], name);
        assert_eq!(run["failures"][index]["source"]["name"], name);
    }
    // Script code stays out of reports, because it may hold hardcoded keys.
    let script = &run["executions"][0]["item"]["event"][0]["script"];
    assert_eq!(script["name"], "chung");
    assert!(!place.read("r.json").contains("pm.test"));
}

#[test]
fn flags_of_newman_trim_what_is_shown() {
    let place = Place::new();
    let source = format!("console.log('chữ log'); {PASS} {FAIL}");
    place.collection(json!([get("A", "/a", &source)]));
    let shown = |flag: &str| {
        let ran = place.s1post(&["run", "c.json", flag]).exits(1);
        assert_eq!(ran.err, "", "{flag}");
        let marks = [
            "C · 1",
            "log chữ log",
            "✓ được",
            "✗ sai",
            "FAILED",
            "Failures",
        ];
        marks.map(|mark| u8::from(ran.out.contains(mark)))
    };
    for (flag, parts) in [
        ("--verbose", [1, 1, 1, 1, 1, 1]),
        ("--reporter-cli-silent", [0, 0, 0, 0, 0, 0]),
        ("--reporter-cli-no-banner", [0, 1, 1, 1, 1, 1]),
        ("--reporter-cli-no-console", [1, 0, 1, 1, 1, 1]),
        ("--reporter-cli-no-assertions", [1, 1, 0, 0, 1, 1]),
        ("--reporter-cli-no-success-assertions", [1, 1, 0, 1, 1, 1]),
        ("--reporter-cli-no-summary", [1, 1, 1, 1, 0, 1]),
        ("--reporter-no-failures", [1, 1, 1, 1, 1, 0]),
    ] {
        assert_eq!(shown(flag), parts, "{flag}");
    }
    let ran = place
        .s1post(&["run", "c.json", "--reporter-cli-show-timestamps"])
        .exits(1);
    let line = ran.out.lines().find(|line| line.contains("GET")).unwrap();
    assert!(
        line.starts_with("  [") && line[11..].starts_with("] GET "),
        "{line}"
    );

    let args = [
        "run",
        "c.json",
        "-r",
        "cli,htmlextra",
        "--reporter-htmlextra-export",
        "x.html",
        "--postman-api-key",
        "khóa-1",
    ];
    let ran = place.s1post(&args).exits(1);
    let ignored =
        "! ignored the \"htmlextra\" report, s1post only has: cli, json, junit, html, har, ndjson";
    assert!(ran.out.contains(ignored), "{}", ran.out);
    assert!(!ran.out.contains("khóa-1"));
}

#[test]
fn a_closed_pipe_is_not_an_error() {
    let place = Place::new();
    let items: Vec<_> = (0..200)
        .map(|index| get(&format!("Request {index}"), "/a", PASS))
        .collect();
    place.collection(json!(items));
    let mut child = place
        .command(&["run", "c.json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

/// The variables left in the file after a run is cut short while a request is waiting.
fn left_after(more: &[&str], signal: Option<&str>, code: i32) -> Value {
    let place = Place::new();
    let slow = Reply::text("x").delay(Duration::from_secs(20));
    place.server.reply("/a", slow);
    let mut item = get("A", "/a", PASS);
    let source = "pm.environment.set('refresh_token', 'mới-2');";
    let before = json!({"listen": "prerequest", "script": {"exec": source}});
    item["event"].as_array_mut().unwrap().push(before);
    place.collection(json!([item]));
    let old = json!([{"key": "refresh_token", "value": "cũ-1"}]);
    place.file("e.json", json!({"name": "E", "values": old}));
    let args = [
        "run",
        "c.json",
        "-e",
        "e.json",
        "--export-environment",
        "e.json",
    ];
    let child = place
        .command(&[&args, more].concat())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(signal) = signal {
        while place.server.requests().is_empty() {
            thread::sleep(Duration::from_millis(10));
        }
        let id = child.id().to_string();
        let sent = Command::new("/bin/kill").args([signal, &id]).status();
        assert!(sent.unwrap().success());
    }
    support::Ran::from(child.wait_with_output().unwrap()).exits(code);
    place.read_json("e.json")["values"][0]["value"].take()
}

#[test]
fn a_run_cut_off_by_time_or_signal_keeps_what_scripts_set() {
    assert_eq!(left_after(&["--timeout", "2s"], None, 1), "mới-2");
    assert_eq!(left_after(&[], Some("-TERM"), 143), "mới-2");
    // Closing the terminal window.
    assert_eq!(left_after(&[], Some("-HUP"), 129), "mới-2");
}

#[cfg(unix)]
#[test]
fn nohup_still_outlives_its_terminal() {
    let place = Place::new();
    let slow = Reply::text("x").delay(Duration::from_secs(2));
    place.server.reply("/a", slow);
    place.collection(json!([get("A", "/a", PASS)]));
    let command = "trap '' HUP; exec \"$0\" run c.json";
    let mut quiet = Command::new("/bin/sh");
    quiet
        .args(["-c", command, env!("CARGO_BIN_EXE_s1post")])
        .current_dir(place.dir.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = quiet.spawn().unwrap();
    while place.server.requests().is_empty() {
        thread::sleep(Duration::from_millis(10));
    }
    let id = child.id().to_string();
    let sent = Command::new("/bin/kill").args(["-HUP", &id]).status();
    assert!(sent.unwrap().success());
    support::Ran::from(child.wait_with_output().unwrap()).exits(0);
}

#[test]
fn a_script_that_needs_more_memory_can_have_it() {
    let place = Place::new();
    let hungry = "const a = []; for (let i = 0; i < 40; i++) a.push('x'.repeat(1e6) + i); pm.test('đủ', () => {});";
    place.collection(json!([get("A", "/a", hungry)]));
    place.s1post(&["run", "c.json"]).exits(0);
    let ran = place
        .s1post(&["run", "c.json", "--script-memory", "24"])
        .exits(1);
    assert!(ran.out.contains("memory"), "{}", ran.out);
    place
        .s1post(&["run", "c.json", "--script-memory", "1GB"])
        .exits(0);
    for (value, reason) in [("0", "at least"), ("x", "use MB or GB")] {
        let ran = place
            .s1post(&["run", "c.json", "--script-memory", value])
            .exits(2);
        assert!(ran.err.contains(reason), "{}", ran.err);
    }
}
