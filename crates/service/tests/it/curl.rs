use std::{collections::BTreeSet, fs, process::Command};

use s1post_service::ErrorCode;
use s1post_testkit::{Recorded, Server};
use serde_json::{Value, json};

use crate::support::Bench;

/// Headers each side adds itself, not in the command.
const OWN: [&str; 5] = [
    "accept-encoding",
    "cache-control",
    "connection",
    "expect",
    "content-length",
];

const QUIET: &str = r#"curl() { command curl -s -o /dev/null "$@"; }"#;

/// The meaningful part of a received request, to compare curl with the app.
#[derive(Debug, PartialEq)]
struct Sent {
    method: String,
    target: String,
    headers: BTreeSet<(String, String)>,
    body: String,
}

impl Sent {
    fn of(request: &Recorded) -> Self {
        let kind = request.header("content-type").unwrap_or_default();
        let boundary = kind
            .split_once("boundary=")
            .map(|(_, name)| name.to_owned());
        let mut body = request.text();
        if let Some(boundary) = &boundary {
            body = body.replace(boundary.as_str(), "NGAN");
        }
        if kind.starts_with("application/x-www-form-urlencoded") {
            body = plain(&body);
        }
        let headers = request.headers.iter().filter_map(|(name, value)| {
            let name = name.to_ascii_lowercase();
            let value = match &boundary {
                Some(boundary) => value.replace(boundary.as_str(), "NGAN"),
                None => value.clone(),
            };
            let is_default_agent = name == "user-agent"
                && ["curl/", "s1post/"]
                    .iter()
                    .any(|start| value.starts_with(start));
            (!OWN.contains(&name.as_str()) && !is_default_agent).then_some((name, value))
        });
        Self {
            method: request.method().to_owned(),
            target: plain(request.target()),
            headers: headers.collect(),
            body,
        }
    }
}

/// The two encode different characters, yet the server reads the same.
fn plain(text: &str) -> String {
    let text = text.replace('+', "%20");
    let mut bytes = vec![];
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        let code = after
            .get(..2)
            .and_then(|code| std::str::from_utf8(code).ok())
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        match code.filter(|_| *first == b'%') {
            Some(byte) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            None => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_sends_what_curl_sends() {
    let server = Server::start();
    let bench = Bench::new().await;
    fs::write(bench.root().join("sach.json"), "{\"tên\": \"Số đỏ\"}").unwrap();
    fs::write(bench.root().join("a;b.txt"), "xin chào").unwrap();
    let mut differences = vec![];
    for command in [
        r#"curl URL/don"#,
        r#"curl 'URL/tìm%20kiếm?q=Dế+Mèn&size=2' -A 'may-thu' -e http://b.vn -b 'a=1; b=2'"#,
        r#"curl -X DELETE URL/don/1 -H 'X-Trong;' -H 'Accept:' -H 'X-Ten: Nguyễn'"#,
        r#"curl URL -d a=1 -d 'b=2&c=3' --data-urlencode 'ghi chú=50% & hơn/không?'"#,
        r#"curl URL --data-raw 'xin chào' -H 'Content-Type: text/plain'"#,
        r#"curl URL -d '{"tên":"Số đỏ","n":9007199254740993}' -H 'Content-Type: application/json'"#,
        r#"curl URL -d '{"tên":"Số đỏ"}'"#,
        r#"curl URL -H 'Content-Type: application/json; charset=utf-8' -d $'{"a":"it\'s \u1ebf\n😀"}'"#,
        r#"curl URL --json '{"a":1}' -H 'X-A: b'"#,
        r#"curl URL -H 'Content-Type:' -d 'abc'"#,
        r#"curl URL -d ''"#,
        r#"curl URL --data-binary @sach.json -H 'Content-Type: application/json'"#,
        r#"curl URL -d @sach.json"#,
        r##"curl -G URL/x?c=0 -d a=1 --data-urlencode 'q=1+1 = 2 & "ba"#bốn'"##,
        r#"curl URL/x --url-query 'q=a b' -g"#,
        r#"curl -I URL/x"#,
        r#"curl -X GET URL/x -d a=1"#,
        r#"curl URL -F ten=An -F 'mota=Có dấu;type=text/html' --form-string 'c=@x;y'"#,
        r#"curl URL -F 'f=@"a;b.txt";type=text/plain;filename=y.txt'"#,
        r#"curl URL -F 'f=@sach.json;type=application/json'"#,
        r#"curl -T sach.json URL/kho/"#,
        r#"curl -u 'an:mật khẩu' URL/x"#,
        r#"curl -H 'Authorization: Bearer abc.def' URL/x"#,
        r#"curl -H 'Authorization: Token abc' -u a:b URL/x"#,
        r#"curl --oauth2-bearer abc URL/x"#,
        r#"curl http://an:m%40t@HOST/x"#,
        r#"curl -r 0-9 URL/x --max-time 5"#,
        "curl URL --json @- <<'EOF'\n{\n  \"a\": \"$b\"\n}\nEOF",
        r#"curl 'URL/a\[1\]?x\[\]=1' -sSo /dev/null"#,
        r#"curl -XPUT -HX-A:b -dx=1 URL/x"#,
        r#"curl URL/x -F 'a=b;c=d'"#,
    ] {
        let command = command
            .replace("URL", &server.url(""))
            .replace("HOST", &server.host());
        let before = server.requests().len();
        let ran = Command::new("bash")
            .args(["-c", &format!("{QUIET}\n{command}")])
            .env("HOME", bench.data_dir())
            .env("LC_ALL", "en_US.UTF-8")
            .current_dir(bench.root())
            .output()
            .unwrap();
        assert!(ran.status.success(), "{command}: {ran:?}");
        let parsed = bench.call("curl.parse", json!({ "text": command })).await;
        bench.send(json!({ "doc": parsed["requests"][0] })).await;
        let requests = server.requests();
        let [theirs, ours] = &requests[before..] else {
            panic!("{command}: got {} requests", requests.len() - before);
        };
        let (ours, theirs) = (Sent::of(ours), Sent::of(theirs));
        if ours != theirs {
            differences.push(format!("{command}\n  app:  {ours:?}\n  curl: {theirs:?}"));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn digest_logins_answer_the_server() {
    let server = Server::with_replies(&json!({ "/kin": [
        { "status": 401, "headers": [["WWW-Authenticate", "Digest realm=\"a\", nonce=\"b\", qop=\"auth\""]] },
        { "status": 200 },
    ] }));
    let bench = Bench::new().await;
    let text = format!("curl --digest -u an:1 {}", server.url("/kin"));
    let parsed = bench.call("curl.parse", json!({ "text": text })).await;
    let report = bench.send(json!({ "doc": parsed["requests"][0] })).await;
    assert_eq!(report["response"]["status"], 200);
    let sent = server.requests().pop().unwrap();
    assert!(
        sent.header("authorization")
            .unwrap()
            .starts_with("Digest username=\"an\"")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_and_errors_say_which_command() {
    let bench = Bench::new().await;
    let text = "curl a.vn/1\ncurl a.vn/2 -x may:80";
    let parsed = bench.call("curl.parse", json!({ "text": text })).await;
    assert_eq!(parsed["requests"].as_array().unwrap().len(), 2);
    assert_eq!(parsed["notes"][0]["place"], "command 2");

    let error = bench
        .fails("curl.parse", json!({ "text": "curl a.vn -H 'x" }))
        .await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert_eq!(error.detail, Some(json!({ "line": 1, "column": 14 })));
    assert!(
        error.message.starts_with("line 1, column 14: "),
        "{}",
        error.message
    );
    let formats = bench.call("import.formats", json!({})).await;
    let known: Vec<&Value> = formats
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["id"])
        .collect();
    assert!(known.contains(&&json!("curl")));
}
