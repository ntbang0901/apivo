//! `s1post send` từ lúc gõ lệnh tới mã thoát.

mod support;

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use s1post_testkit::Reply;
use serde_json::json;
use support::Place;

const ANSWER: &str = r#"{"token":"abc","n":1.0}"#;

fn place() -> Place {
    Place::with(
        json!({"/json": {"status": 200, "body": ANSWER, "headers": [["Content-Type", "application/json"]]}}),
    )
}

/// Chạy trong một terminal giả, để thấy đúng những gì người dùng thấy. Lệnh `script` của Linux có
/// cú pháp khác nên các test này chỉ chạy trên macOS.
#[cfg(target_os = "macos")]
fn on_a_terminal(place: &Place, args: &[&str]) -> support::Ran {
    let mut command = std::process::Command::new("/usr/bin/script");
    command
        .args(["-q", "/dev/null", env!("CARGO_BIN_EXE_s1post")])
        .args(args)
        .current_dir(place.dir.path())
        .env_clear()
        .env("HOME", place.dir.path())
        .stdin(std::process::Stdio::null());
    let mut ran = support::Ran::from(command.output().unwrap());
    // Terminal đổi "\n" thành "\r\n", và "script" in thêm ký tự kết thúc của stdin rỗng.
    ran.out = ran.out.replace("\r\n", "\n").replace("^D\u{8}\u{8}", "");
    ran
}

#[test]
fn a_pipe_gets_exactly_the_body() {
    let place = place();
    let ran = place.s1post(&["send", &place.server.url("/json")]).exits(0);
    assert_eq!(ran.out, ANSWER);
    assert!(ran.err.starts_with("HTTP/1.1 200 OK · "), "{}", ran.err);
    assert_eq!(ran.err.lines().count(), 1);
    let ran = place
        .s1post(&["send", &place.server.url("/json"), "-b"])
        .exits(0);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), (ANSWER, ""));

    let bytes: Vec<u8> = (0..=255).collect();
    place
        .server
        .reply("/nhi-phan", Reply::new(200).body(bytes.clone()));
    let url = place.server.url("/nhi-phan");
    let output = place.command(&["send", &url]).output().unwrap();
    assert_eq!(output.stdout, bytes);
    let ran = place.s1post(&["send", &url, "-o", "ra/x.bin"]).exits(0);
    assert_eq!(ran.out, "");
    assert_eq!(fs::read(place.path("ra/x.bin")).unwrap(), bytes);
}

#[cfg(target_os = "macos")]
#[test]
fn a_terminal_gets_the_status_the_headers_and_a_readable_body() {
    let place = place();
    let url = place.server.url("/json");
    let ran = on_a_terminal(&place, &["send", &url, "--color", "off"]).exits(0);
    let lines: Vec<_> = ran.out.lines().collect();
    assert!(
        lines[0].starts_with("HTTP/1.1 200 OK · ") && lines[0].ends_with(" · 23 B"),
        "{lines:?}"
    );
    assert_eq!(lines[1], "Content-Type: application/json");
    assert_eq!(
        lines[3..],
        ["", "{", "  \"token\": \"abc\",", "  \"n\": 1.0", "}"]
    );

    let ran = on_a_terminal(&place, &["send", &url, "-b"]).exits(0);
    assert!(
        ran.out.starts_with("{\n  \x1b[36m\"token\"\x1b[0m: "),
        "{}",
        ran.out
    );

    place
        .server
        .reply("/anh", Reply::new(200).body(vec![0, 159, 146, 150]));
    let ran = on_a_terminal(&place, &["send", &place.server.url("/anh")]).exits(0);
    assert!(
        ran.out
            .contains("(dữ liệu nhị phân, 4 B). Thêm -o FILE để lưu lại"),
        "{}",
        ran.out
    );

    // Server lạ có thể gửi mã điều khiển terminal.
    place.server.reply("/doc", Reply::text("a\x1b[2Jb"));
    let ran = on_a_terminal(&place, &["send", &place.server.url("/doc"), "-b"]).exits(0);
    assert_eq!(ran.out, "a\u{fffd}[2Jb\n");

    let latin = Reply::new(200)
        .header("Content-Type", "text/plain; charset=iso-8859-1")
        .body(vec![b'c', 0xe0]);
    place.server.reply("/latin", latin);
    let ran = on_a_terminal(&place, &["send", &place.server.url("/latin"), "-b"]).exits(0);
    assert_eq!(ran.out, "cà\n");
}

#[cfg(target_os = "macos")]
#[test]
fn a_redirect_says_where_it_ended() {
    let place = Place::with(
        json!({"/cu": {"status": 302, "headers": [["Location", "/moi"]]}, "/moi": {"status": 200, "body": "tới"}}),
    );
    let ran = on_a_terminal(
        &place,
        &["send", &place.server.url("/cu"), "--color", "off"],
    )
    .exits(0);
    let expected = format!("↳ đã chuyển hướng tới {}", place.server.url("/moi"));
    assert_eq!(ran.out.lines().next(), Some(expected.as_str()));
}

#[test]
fn what_is_typed_is_what_is_sent() {
    let place = place();
    place.file("a.txt", "{{x}}\n");
    let port = place.server.host().split(':').nth(1).unwrap().to_owned();
    let short = format!(":{port}/a");
    let url = place.server.url("/a");
    let send = |args: &[&str], stdin: &str| {
        place
            .s1post_reading(&[&["send"], args].concat(), stdin.as_bytes())
            .exits(0);
        place.server.requests().pop().unwrap()
    };
    let sent = send(&[&short], "");
    assert_eq!(
        (sent.line.as_str(), sent.header("host")),
        (
            "GET /a HTTP/1.1",
            Some(format!("localhost:{port}").as_str())
        )
    );

    let sent = send(
        &[
            "put",
            &url,
            "-H",
            "X-A: {{x}}",
            "-d",
            "{\"a\": \"{{x}}\"}",
            "--env-var",
            "x=1",
        ],
        "",
    );
    assert_eq!(
        (sent.method(), sent.text().as_str()),
        ("PUT", "{\"a\": \"1\"}")
    );
    assert_eq!(
        (sent.header("x-a"), sent.header("content-type")),
        (Some("1"), Some("application/json"))
    );

    let sent = send(&["GET", &url, "-d", "a=1&b=2"], "");
    assert_eq!((sent.method(), sent.text().as_str()), ("GET", "a=1&b=2"));
    assert_eq!(
        sent.header("content-type"),
        Some("application/x-www-form-urlencoded")
    );

    let sent = send(&[&url, "-d", "@a.txt", "--env-var", "x=1"], "");
    assert_eq!(
        (sent.text().as_str(), sent.header("content-type")),
        ("{{x}}\n", Some("text/plain"))
    );
    let sent = send(&[&url, "-d", "-", "--env-var", "x=1"], "[\"{{x}}\"]\n");
    assert_eq!(
        (sent.text().as_str(), sent.header("content-type")),
        ("[\"{{x}}\"]\n", Some("application/json"))
    );

    let sent = send(&[&url, "-F", "a=1", "-F", "f=@a.txt"], "");
    assert!(
        sent.header("content-type")
            .unwrap()
            .starts_with("multipart/form-data; boundary=")
    );
    assert!(
        sent.text()
            .contains("filename=\"a.txt\"\r\nContent-Type: text/plain\r\n\r\n{{x}}\n\r\n"),
        "{}",
        sent.text()
    );
    let sent = send(&[&url, "--urlencoded", "-F", "a=1 2"], "");
    assert_eq!(sent.text(), "a=1%202");

    let sent = send(&[&url, "-u", "an:{{x}}", "--env-var", "x=1"], "");
    assert_eq!(sent.header("authorization"), Some("Basic YW46MQ=="));
}

#[test]
fn files_may_be_anywhere_because_the_user_typed_them() {
    let place = Place::new();
    fs::create_dir(place.path("trong")).unwrap();
    place.file("a.txt", "ngoài");
    let ran = place.s1post(&[
        "send",
        &place.server.url("/a"),
        "-d",
        "@../a.txt",
        "--working-dir",
        "trong",
    ]);
    ran.exits(0);
    assert_eq!(place.server.requests()[0].text(), "ngoài");
}

#[test]
fn an_error_status_or_no_answer_is_a_failure() {
    let place = Place::with(json!({
        "/500": {"status": 500, "body": "hỏng"},
        "/302": {"status": 302, "headers": [["Location", "/500"]]},
    }));
    let url = place.server.url("/500");
    let ran = place.s1post(&["send", &url]).exits(1);
    assert_eq!(ran.out, "hỏng");
    assert!(ran.err.starts_with("HTTP/1.1 500 "), "{}", ran.err);
    let ran = place.s1post(&["send", &url, "--json"]).exits(1);
    assert_eq!(ran.json()["result"], "failed");
    let moved = place.server.url("/302");
    place
        .s1post(&["send", &moved, "--ignore-redirects"])
        .exits(0);

    let ran = place.s1post(&["send", "http://127.0.0.1:1/a"]).exits(1);
    assert_eq!(ran.out, "");
    assert!(
        ran.err
            .contains("✗ Không gửi được: không kết nối được tới 127.0.0.1:1"),
        "{}",
        ran.err
    );
}

#[test]
fn an_answer_cut_short_is_still_shown() {
    let place = Place::new();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a", server.local_addr().unwrap());
    let answer = thread::spawn(move || {
        for _ in 0..2 {
            let (mut client, _) = server.accept().unwrap();
            let _ = client.read(&mut [0; 4096]).unwrap();
            client
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\nhalf")
                .unwrap();
        }
    });
    let ran = place.s1post(&["send", &url]).exits(1);
    assert_eq!(ran.out, "half");
    assert!(ran.err.starts_with("HTTP/1.1 200 OK"), "{}", ran.err);
    assert!(
        ran.err.contains("✗ Nhận chưa hết câu trả lời"),
        "{}",
        ran.err
    );
    place.s1post(&["send", &url, "-o", "ra.txt"]).exits(1);
    assert_eq!(place.read("ra.txt"), "half");
    answer.join().unwrap();
}

#[test]
fn a_script_reads_only_the_files_the_user_typed() {
    let place = Place::new();
    fs::create_dir(place.path("trong")).unwrap();
    place.file("a.txt", "đã gõ");
    place.file("khác.txt", "không gõ");
    let url = place.server.url("/a");
    let send = |file: &str, code: i32| {
        let source = format!("pm.request.body.update({{mode: 'file', file: {{src: '{file}'}}}});");
        place.file("trước.js", source);
        let args = [
            "send",
            &url,
            "-d",
            "@../a.txt",
            "--working-dir",
            "trong",
            "--script-before",
            "trước.js",
        ];
        place.s1post(&args).exits(code)
    };
    send("../a.txt", 0);
    let ran = send("../khác.txt", 1);
    assert!(
        ran.err.contains("nằm ngoài thư mục làm việc"),
        "{}",
        ran.err
    );
    assert_eq!(place.server.trail(), "/a");
}

#[test]
fn a_mistake_sends_nothing() {
    let place = place();
    let url = place.server.url("/a");
    for (args, reason) in [
        (
            &["-d", "@không.txt"][..],
            "không mở được file không.txt: không có file này",
        ),
        (&["-o", "a.txt/x"], "không ghi được a.txt/x"),
        (&["--har", "a.txt/x"], "không ghi được a.txt/x"),
        (&["-H", "sai"], "header cần dạng"),
        (&["--script-after", "không.js"], "không đọc được không.js"),
    ] {
        place.file("a.txt", "");
        let ran = place.s1post(&[&["send", &url], args].concat());
        assert!(
            ran.code > 0 && ran.err.contains(reason),
            "{args:?}: {ran:?}"
        );
        assert_eq!(ran.out, "");
    }
    assert_eq!(place.server.trail(), "");
}

#[test]
fn scripts_run_and_a_failed_test_is_a_failure() {
    let place = place();
    place.file(
        "before.js",
        "pm.environment.set('p', 'json'); console.log('trước');",
    );
    place.file(
        "after.js",
        "pm.test('có token', () => pm.expect(pm.response.json().token).to.equal('abc'));",
    );
    let url = place.server.url("/{{p}}");
    let args = [
        "send",
        &url,
        "--script-before",
        "before.js",
        "--script-after",
        "after.js",
    ];
    let ran = place.s1post(&args).exits(0);
    assert_eq!(ran.out, ANSWER);
    let (_, after) = ran.err.split_once('\n').unwrap();
    assert_eq!(after, "  log trước\n  ✓ có token\n");

    place.file(
        "after.js",
        "pm.test('sai', () => pm.expect(1).to.equal(2));",
    );
    let ran = place.s1post(&args).exits(1);
    assert!(
        ran.err
            .contains("  ✗ sai\n    AssertionError: expected 1 to equal 2"),
        "{}",
        ran.err
    );
}

#[test]
fn verbose_shows_the_conversation_and_keeps_the_body_clean() {
    let place = place();
    let url = place.server.url("/json");
    let ran = place
        .s1post(&[
            "send",
            &url,
            "-v",
            "-d",
            "xin chào",
            "--bearer",
            "mật-khẩu-1",
        ])
        .exits(0);
    assert_eq!(ran.out, ANSWER);
    for part in [
        "> POST /json HTTP/1.1",
        "> Authorization: Bearer ****",
        "> xin chào",
        "< HTTP/1.1 200 OK",
        "chờ ",
    ] {
        assert!(ran.err.contains(part), "{part}: {}", ran.err);
    }
    // Body của câu trả lời đã nằm ở stdout, in hai lần thì khó đọc.
    assert!(
        !ran.err.contains("token") && !ran.err.contains("mật-khẩu"),
        "{}",
        ran.err
    );
    let ran = place
        .s1post(&[
            "send",
            &url,
            "-v",
            "--bearer",
            "mật-khẩu-1",
            "--show-secrets",
        ])
        .exits(0);
    assert!(
        ran.err.contains("> Authorization: Bearer mật-khẩu-1"),
        "{}",
        ran.err
    );
}

#[test]
fn secrets_of_the_environment_stay_hidden() {
    let place = place();
    let values = json!([
        {"key": "khóa", "value": "bí mật", "type": "secret", "enabled": true},
        {"key": "t", "value": "tok-12345", "enabled": true},
    ]);
    place.file("env.json", json!({"name": "E", "values": values}));
    place.file(
        "a.js",
        "console.log(pm.environment.get('khóa'), pm.environment.get('t'));",
    );
    let url = place.server.url("/a");
    let args = [
        "send",
        &url,
        "-e",
        "env.json",
        "--bearer",
        "{{t}}",
        "--script-after",
        "a.js",
    ];
    let ran = place.s1post(&args).exits(0);
    assert!(ran.err.ends_with("\n  log **** ****\n"), "{}", ran.err);
    let ran = place
        .s1post(&[&args[..], &["--show-secrets"]].concat())
        .exits(0);
    assert!(
        ran.err.ends_with("\n  log bí mật tok-12345\n"),
        "{}",
        ran.err
    );

    // Giá trị cũ vẫn là bí mật, dù script đã đổi sang giá trị mới.
    place.file("a.js", "pm.environment.set('khóa', 'mới');");
    let ran = place
        .s1post(&[&args[..], &["-v", "-H", "X-A: {{khóa}}"]].concat())
        .exits(0);
    assert!(ran.err.contains("> X-A: ****\n"), "{}", ran.err);
}

#[test]
fn json_is_one_line_with_everything() {
    let place = place();
    place.file("after.js", "pm.test('ổn', () => {});");
    let url = place.server.url("/json");
    let ran = place
        .s1post(&["send", &url, "--json", "--script-after", "after.js"])
        .exits(0);
    assert_eq!((ran.out.lines().count(), ran.err.as_str()), (1, ""));
    let shown = ran.json();
    assert_eq!(
        (&shown["result"], &shown["tests"][0]["name"]),
        (&json!("passed"), &json!("ổn"))
    );
    let answer = &shown["traffic"][0]["hops"][0]["response"];
    assert_eq!(answer["status"], 200);
    assert_eq!(answer["body"]["text"], r#"{"token":"****","n":1.0}"#);

    let failed = place
        .s1post(&["send", "http://127.0.0.1:1", "--json"])
        .exits(1);
    assert_eq!(failed.json()["result"], "failed");
}

#[test]
fn a_dry_run_shows_the_request_and_sends_nothing() {
    let place = place();
    let url = place.server.url("/a?b=1");
    let args = ["send", &url, "-u", "an:1", "-d", "xin chào", "--dry-run"];
    let ran = place.s1post(&args).exits(0);
    for part in [
        "> POST /a?b=1 HTTP/1.1",
        "> Authorization: Basic ****",
        "> xin chào",
    ] {
        assert!(ran.out.contains(part), "{part}: {}", ran.out);
    }
    let shown = place
        .s1post(&[&args[..], &["--json"]].concat())
        .exits(0)
        .json();
    assert_eq!(shown["result"], "preview");
    assert_eq!(shown["preview"]["method"], "POST");
    assert_eq!(shown["preview"]["url"], url);
    assert_eq!(shown["preview"]["body"][0]["text"], "xin chào");
    assert_eq!(place.server.trail(), "");
}

#[test]
fn a_bad_status_is_tried_again() {
    let place = Place::with(json!({"/a": [{"status": 503}, {"status": 200, "body": "được"}]}));
    let url = place.server.url("/a");
    let ran = place
        .s1post(&["send", &url, "--retry", "3", "--retry-delay", "0"])
        .exits(0);
    assert_eq!(ran.out, "được");
    assert!(
        ran.err.contains("503 Service Unavailable") && ran.err.contains("↻ thử lại, lần 2"),
        "{}",
        ran.err
    );
    assert_eq!(place.server.trail(), "/a /a");
}

#[test]
fn cookies_and_traffic_can_be_kept() {
    let place =
        Place::with(json!({"/a": {"status": 200, "headers": [["Set-Cookie", "s=1; Path=/"]]}}));
    let url = place.server.url("/a");
    let args = [
        "send",
        &url,
        "--cookie-jar",
        "jar",
        "--export-cookie-jar",
        "jar",
        "--har",
        "a.har",
    ];
    place.s1post(&args).exits(0);
    place.s1post(&args).exits(0);
    assert_eq!(place.server.requests()[1].header("cookie"), Some("s=1"));
    let har = place.read_json("a.har");
    assert_eq!(har["log"]["entries"][0]["request"]["url"], url);
}
#[cfg(unix)]
#[test]
fn a_body_that_does_not_fit_does_not_lose_the_new_session() {
    let place = Place::new();
    let reply = Reply::text("x".repeat(20_000)).header("Set-Cookie", "s=1; Path=/");
    place.server.reply("/a", reply);
    let url = place.server.url("/a");
    for (jar, more) in [("a.jar", &[][..]), ("b.jar", &["-o", "body"])] {
        let mut limited = std::process::Command::new("/bin/sh");
        limited
            .args(["-c", "trap '' XFSZ; ulimit -f 4; exec \"$0\" \"$@\" > out"])
            .arg(env!("CARGO_BIN_EXE_s1post"))
            .args(["send", &url, "--export-cookie-jar", jar])
            .args(more)
            .current_dir(place.dir.path());
        support::Ran::from(limited.output().unwrap()).exits(2);
        assert!(place.read(jar).contains("\"s\""), "{jar}");
    }
}

#[test]
fn the_old_way_of_encoding_urls_is_one_flag_away() {
    let place = place();
    let url = place.server.url("/json?q=a(b)*c%zz");
    place.s1post(&["send", &url]).exits(0);
    place.s1post(&["send", &url, "--url-rules", "old"]).exits(0);
    let requests = place.server.requests();
    let targets: Vec<_> = requests.iter().map(|one| one.target()).collect();
    assert_eq!(targets, ["/json?q=a(b)*c%zz", "/json?q=a%28b%29%2Ac%25zz"]);
}
