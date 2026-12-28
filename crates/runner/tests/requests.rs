//! Requests go on the wire exactly as the collection describes them.

mod support;

use std::{fs, path::PathBuf};

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_runner::{AwsSource, Event, FileAccess, ItemOutcome, RunnerConfig, Source};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{
    Ran, after, before, collection, config, get, item, options, run, run_with, scripted,
};

fn basic(user: &str, password: &str) -> Value {
    json!({"type": "basic", "basic": [
        {"key": "username", "value": user}, {"key": "password", "value": password},
    ]})
}

fn with(mut item: Value, key: &str, value: Value) -> Value {
    item["request"][key] = value;
    item
}

fn behaving(mut item: Value, settings: Value) -> Value {
    item["protocolProfileBehavior"] = settings;
    item
}

fn post(path: &str, body: Value) -> Value {
    with(with(get("A", path), "method", json!("POST")), "body", body)
}

fn traffic(ran: &Ran) -> Vec<(Source, Option<u16>)> {
    let pick = |event: &Event| match event {
        Event::Traffic { source, result, .. } => {
            let status = result
                .as_ref()
                .ok()
                .map(|exchange| exchange.response().status);
            Some((*source, status))
        }
        _ => None,
    };
    ran.events.iter().filter_map(pick).collect()
}

/// A directory for one test, with the given files.
fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("s1post-runner-{}-{name}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    for (file, content) in files {
        fs::write(path.join(file), content).unwrap();
    }
    path
}

fn error(ran: &Ran) -> String {
    ran.reports()[0].error().unwrap_or_default()
}

#[tokio::test]
async fn headers_go_out_in_the_order_postman_uses() {
    let server = Server::start();
    let typed = json!([
        {"key": "X-First", "value": "1"},
        {"key": "accept", "value": "text/html"},
        {"key": "X-Off", "value": "1", "disabled": true},
        {"key": "x-last", "value": "2"},
    ]);
    let body = json!({"mode": "raw", "raw": "{\"a\": 1} // ghi chú", "options": {"raw": {"language": "json"}}});
    let request = with(
        with(post("/a?b=c d", body), "header", typed),
        "auth",
        basic("u", "p"),
    );
    run(&server, collection(&[request])).await;
    let sent = &server.requests()[0];
    assert_eq!(sent.line, "POST /a?b=c%20d HTTP/1.1");
    assert_eq!(sent.text(), "{\"a\": 1} ");
    let names: Vec<_> = sent.headers.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "X-First",
            "accept",
            "x-last",
            "Content-Type",
            "Authorization",
            "User-Agent",
            "Cache-Control",
            "Host",
            "Accept-Encoding",
            "Connection",
            "Content-Length",
        ]
    );
    assert_eq!(sent.header("content-type"), Some("application/json"));
    assert_eq!(sent.header("authorization"), Some("Basic dTpw"));
    assert_eq!(sent.header("host"), Some(server.host().as_str()));
}

#[tokio::test]
async fn automatic_headers_can_be_turned_off() {
    let server = Server::start();
    let off = json!({"disabledSystemHeaders": {"user-agent": true, "accept-encoding": true, "cache-control": true}});
    run(&server, collection(&[behaving(get("A", "/a"), off)])).await;
    let names: Vec<_> = server.requests()[0]
        .headers
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(names, ["Accept", "Host", "Connection"]);
}

#[tokio::test]
async fn auth_comes_from_the_nearest_level_that_has_one() {
    let server = Server::start();
    let bearer = json!({"type": "bearer", "bearer": [{"key": "token", "value": "{{token}}"}]});
    let mut all = collection(&[
        get("Từ collection", "/1"),
        json!({"name": "F", "auth": basic("f", "f"), "item": [
            get("Từ folder", "/2"),
            with(get("Tự có", "/3"), "auth", basic("r", "r")),
            with(get("Không dùng", "/4"), "auth", json!({"type": "noauth"})),
        ]}),
    ]);
    all["auth"] = bearer;
    all["variable"] = json!([{"key": "token", "value": "T"}]);
    let ran = run(&server, all).await;
    let sent: Vec<_> = server
        .requests()
        .iter()
        .map(|request| request.header("authorization").map(str::to_owned))
        .collect();
    let expected = [
        Some("Bearer T"),
        Some("Basic Zjpm"),
        Some("Basic cjpy"),
        None,
    ];
    assert_eq!(sent, expected.map(|value| value.map(str::to_owned)));
    assert!(ran.warnings().is_empty(), "{:?}", ran.warnings());
}

#[tokio::test]
async fn digest_asks_first_and_then_logs_in() {
    let challenge = "Digest realm=\"r\", nonce=\"n\", qop=\"auth\"";
    let server = Server::with_replies(&json!({"/a": [
        {"status": 401, "headers": [["WWW-Authenticate", challenge]]},
        {"status": 200},
    ]}));
    let digest = json!({"type": "digest", "digest": [
        {"key": "username", "value": "u"}, {"key": "password", "value": "p"},
    ]});
    let request = with(
        scripted("A", "/a", &[after("console.log(pm.response.code);")]),
        "auth",
        digest,
    );
    let ran = run(&server, collection(&[request])).await;
    let seen = traffic(&ran);
    assert_eq!(
        seen,
        [(Source::Login, Some(401)), (Source::Request, Some(200))]
    );
    assert_eq!(ran.console(), ["200"]);
    let requests = server.requests();
    assert_eq!(requests[0].header("authorization"), None);
    let answer = requests[1].header("authorization").unwrap();
    assert!(answer.starts_with("Digest username=\"u\""), "{answer}");
}

fn digest_login() -> Value {
    json!({"type": "digest", "digest": [
        {"key": "username", "value": "u"}, {"key": "password", "value": "p"},
    ]})
}

/// Sends the server got: path, and the nonce and count when signed.
fn signed_trail(server: &Server) -> Vec<String> {
    let field = |text: &str, name: &str| {
        let (_, rest) = text.split_once(&format!("{name}="))?;
        Some(rest.split(',').next()?.trim_matches('"').to_owned())
    };
    let requests = server.requests();
    let line = |it: &s1post_testkit::Recorded| {
        let signed = it.header("authorization").map(|text| {
            let part = |name| field(text, name).unwrap();
            format!(" {} {}", part(" nonce"), part("nc"))
        });
        format!("{}{}", it.target(), signed.unwrap_or_default())
    };
    requests.iter().map(line).collect()
}

fn challenge(nonce: &str) -> Value {
    let text = format!("Digest realm=\"r\", nonce=\"{nonce}\", qop=\"auth\"");
    json!({"status": 401, "headers": [["WWW-Authenticate", text]]})
}

#[tokio::test]
async fn an_inherited_digest_login_is_reused_until_the_server_refuses_it() {
    let ok = json!({"status": 200});
    let server = Server::with_replies(&json!({
        "/a": [challenge("n1"), ok, ok, ok],
        "/b": [ok, challenge("n2"), ok],
    }));
    let mut collection = collection(&[get("A", "/a"), get("B", "/b")]);
    collection["auth"] = digest_login();
    let mut twice = options(&server);
    twice.iterations = Some(2);
    let ran = run_with(config(), collection, twice).await;
    assert_eq!(
        signed_trail(&server),
        [
            "/a",
            "/a n1 00000001",
            "/b n1 00000002",
            "/a n1 00000003",
            "/b n1 00000004",
            "/b n2 00000001",
        ]
    );
    assert!(ran.reports().iter().all(|report| !report.failed()));
}

#[tokio::test]
async fn a_digest_login_stays_with_its_server_and_its_owner() {
    let ok = json!({"status": 200});
    let replies = |nonce: &str| json!({"/a": [challenge(nonce), ok, challenge(nonce), ok]});
    let (one, two) = (
        Server::with_replies(&replies("n1")),
        Server::with_replies(&replies("n2")),
    );
    let elsewhere = support::item(
        "B",
        json!({"method": "GET", "url": two.url("/a")}),
        json!([]),
    );
    // Auth written on the request itself is shared with nobody.
    let own = with(get("C", "/a"), "auth", digest_login());
    let mut collection = collection(&[get("A", "/a"), elsewhere, own]);
    collection["auth"] = digest_login();
    run(&one, collection).await;
    let expected = ["/a", "/a n1 00000001", "/a", "/a n1 00000001"];
    assert_eq!(signed_trail(&one), expected);
    assert_eq!(signed_trail(&two), ["/a", "/a n2 00000001"]);
}

/// NTLM's second message, sent by the server.
fn ntlm_challenge() -> String {
    let info = b"\x02\0\x0c\0D\0o\0m\0a\0i\0n\0\0\0\0\0";
    let mut message = b"NTLMSSP\0\x02\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    message.extend(0xa289_8205_u32.to_le_bytes());
    message.extend(b"\x01\x23\x45\x67\x89\xab\xcd\xef\0\0\0\0\0\0\0\0");
    message.extend([20, 0, 20, 0, 48, 0, 0, 0]);
    message.extend(info);
    format!("NTLM {}", STANDARD.encode(message))
}

#[tokio::test]
async fn ntlm_logs_in_on_a_single_connection() {
    let server = Server::with_replies(&json!({"/a": [
        {"status": 401, "headers": [["WWW-Authenticate", "NTLM"]]},
        {"status": 401, "headers": [["WWW-Authenticate", ntlm_challenge()]]},
        {"status": 200},
    ]}));
    let ntlm = json!({"type": "ntlm", "ntlm": [
        {"key": "username", "value": "u"}, {"key": "password", "value": "p"},
    ]});
    let items = [
        get("Trước", "/trước"),
        with(get("A", "/a"), "auth", ntlm),
        get("Sau", "/sau"),
    ];
    let ran = run(&server, collection(&items)).await;
    let codes: Vec<_> = traffic(&ran)
        .into_iter()
        .filter_map(|(source, code)| Some((source, code?)))
        .collect();
    assert_eq!(
        codes,
        [
            (Source::Request, 200),
            (Source::Login, 401),
            (Source::Login, 401),
            (Source::Request, 200),
            (Source::Request, 200),
        ]
    );
    let login: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|r| r.target() == "/a")
        .collect();
    assert!(
        login
            .iter()
            .all(|request| request.connection == login[0].connection)
    );
    // An authenticated connection is not reused for another request.
    let others = server.requests().into_iter().filter(|r| r.target() != "/a");
    assert!(
        others
            .into_iter()
            .all(|request| request.connection != login[0].connection)
    );
}

#[tokio::test]
async fn a_blank_aws_key_comes_from_the_profile() {
    let home = folder(
        "aws",
        &[
            (
                "credentials",
                "[work]\naws_access_key_id = AKPROFILE\naws_secret_access_key = s\naws_session_token = tok\n",
            ),
            ("config", "[profile work]\nregion = ap-southeast-1\n"),
        ],
    );
    let auth = |key: &str| {
        json!({"type": "awsv4", "awsv4": [
            {"key": "accessKey", "value": key}, {"key": "secretKey", "value": "x"}, {"key": "service", "value": "s3"},
        ]})
    };
    let server = Server::start();
    let aws = |profile: &str| {
        Some(AwsSource {
            directory: home.clone(),
            profile: Some(profile.to_owned()),
        })
    };
    let own = RunnerConfig {
        aws: aws("work"),
        ..config()
    };
    let mut placed = auth("");
    placed["awsv4"]
        .as_array_mut()
        .unwrap()
        .push(json!({"key": "region", "value": "us-west-2"}));
    let items = [auth(""), auth("AKTYPED"), placed].map(|auth| with(get("A", "/a"), "auth", auth));
    run_with(own, collection(&items), options(&server)).await;
    let requests = server.requests();
    let signed = |at: usize| {
        requests[at]
            .header("authorization")
            .unwrap_or_default()
            .to_owned()
    };
    assert!(signed(0).contains("Credential=AKPROFILE/"), "{}", signed(0));
    assert!(signed(0).contains("/ap-southeast-1/s3/"), "{}", signed(0));
    assert_eq!(requests[0].header("x-amz-security-token"), Some("tok"));
    assert!(signed(1).contains("Credential=AKTYPED/"), "{}", signed(1));
    assert!(signed(2).contains("/us-west-2/s3/"), "{}", signed(2));

    let own = RunnerConfig {
        aws: aws("gõ sai"),
        ..config()
    };
    let ran = run_with(own, collection(&items[..1]), options(&server)).await;
    match &ran.reports()[0].outcome {
        ItemOutcome::NotSent(reason) => assert!(
            reason.starts_with("could not get AWS keys: there is no AWS profile \"gõ sai\""),
            "{reason}"
        ),
        other => panic!("{other:?}"),
    }
    fs::remove_dir_all(home).unwrap();
}

#[tokio::test]
async fn an_auth_that_cannot_be_used_is_reported_and_the_request_still_goes() {
    let broken_key = json!({"type": "jwt", "jwt": [
        {"key": "algorithm", "value": "RS256"}, {"key": "privateKey", "value": "không phải khóa"},
        {"key": "payload", "value": "{}"}, {"key": "addTokenTo", "value": "header"},
    ]});
    for (auth, reason) in [
        (json!({"type": "lạ", "lạ": []}), "lạ"),
        (broken_key, "could not sign"),
    ] {
        let server = Server::start();
        let request = with(get("A", "/a"), "auth", auth);
        let ran = run(&server, collection(&[request])).await;
        assert_eq!(server.trail(), "/a");
        assert_eq!(server.requests()[0].header("authorization"), None);
        assert!(ran.warnings()[0].contains(reason), "{:?}", ran.warnings());
    }
}

#[tokio::test]
async fn login_written_in_the_url_becomes_a_header_and_never_leaks() {
    let server = Server::start();
    server.reply("/a", Reply::new(302).header("Location", "/b"));
    let url = server
        .url("/a")
        .replace("http://", "http://an:b%C3%AD%20m%E1%BA%ADt@");
    let ran = run(
        &server,
        collection(&[with(get("A", ""), "url", json!(url))]),
    )
    .await;
    assert_eq!(server.trail(), "/a /b");
    let requests = server.requests();
    // "an:bí mật"
    assert_eq!(
        requests[0].header("authorization"),
        Some("Basic YW46YsOtIG3huq10")
    );
    assert_eq!(requests[0].header("host"), Some(server.host().as_str()));
    let referer = requests[1].header("referer").unwrap_or_default();
    assert!(
        !referer.contains("an:") && !referer.contains('@'),
        "{referer}"
    );
    assert!(!ran.reports()[0].failed());
}

#[tokio::test]
async fn system_variables_only_come_from_what_was_allowed() {
    let server = Server::start();
    let config = RunnerConfig {
        environment: [("KHÓA".to_owned(), "k1".to_owned())].into(),
        ..config()
    };
    let items = [get("A", "/{{env:KHÓA}}/{{env:PATH}}")];
    let ran = run_with(config, collection(&items), options(&server)).await;
    assert_eq!(server.trail(), "/k1/%7B%7Benv:PATH%7D%7D");
    assert!(
        ran.warnings()[0].contains("env:PATH"),
        "{:?}",
        ran.warnings()
    );
}

#[tokio::test]
async fn an_undeclared_variable_is_reported_or_stops_the_request() {
    let server = Server::start();
    let request = with(
        get("A", "/{{x}}"),
        "header",
        json!([{"key": "H", "value": "{{y}} {{x}}"}, {"key": "Off", "value": "{{z}}", "disabled": true}]),
    );
    let ran = run(&server, collection(std::slice::from_ref(&request))).await;
    assert_eq!(ran.warnings(), ["undeclared variables: x, y"]);
    assert_eq!(server.trail(), "/%7B%7Bx%7D%7D");

    let mut strict = options(&server);
    strict.require_variables = true;
    let ran = run_with(config(), collection(&[request]), strict).await;
    assert_eq!(server.requests().len(), 1);
    assert_eq!(error(&ran), "undeclared variables: x, y");
    assert!(ran.reports()[0].failed());
}

#[tokio::test]
async fn a_request_stopped_for_a_missing_variable_still_runs_its_tests() {
    let server = Server::start();
    let script = "pm.test('có response', () => pm.expect(pm.response).to.exist);
        pm.execution.setNextRequest('C');";
    let items = [
        scripted("A", "/{{x}}", &[after(script)]),
        get("B", "/b"),
        get("C", "/c"),
    ];
    let mut strict = options(&server);
    strict.require_variables = true;
    let ran = run_with(config(), collection(&items), strict).await;
    assert_eq!(ran.tests().len(), 1);
    assert_eq!(server.trail(), "/c");
}

#[tokio::test]
async fn only_what_is_sent_needs_its_variables() {
    let server = Server::start();
    let raw = |text: &str, language: &str| json!({"mode": "raw", "raw": text, "options": {"raw": {"language": language}}});
    let request = |method: &str, path: &str, more: Value| {
        let mut request = json!({"method": method, "url": server.url(path)});
        request
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        support::item("A", request, json!([]))
    };
    let mut strict = options(&server);
    strict.require_variables = true;
    let sent = [
        request("POST", "/a", json!({"body": raw("{} // {{x}}", "json")})),
        request("GET", "/a", json!({"body": raw("{{x}}", "text")})),
        request("GET", "/a#{{x}}", json!({})),
        request(
            "GET",
            "/a",
            json!({"header": [{"key": "", "value": "{{x}}"}]}),
        ),
    ];
    let ran = run_with(config(), collection(&sent), strict.clone()).await;
    assert_eq!(server.trail(), "/a /a /a /a", "{:?}", ran.warnings());
    assert!(ran.warnings().is_empty(), "{:?}", ran.warnings());

    let stopped = [
        request(
            "POST",
            "/a",
            json!({"body": raw("{\"a\": \"{{x}}\"}", "json")}),
        ),
        request("GET", "/a?q={{x}}", json!({})),
    ];
    let ran = run_with(config(), collection(&stopped), strict).await;
    assert_eq!(server.requests().len(), 4);
    assert!(ran.reports().iter().all(|report| report.failed()));
}

#[tokio::test]
async fn a_preview_builds_everything_but_sends_nothing() {
    let server = Server::start();
    let before = before(
        "pm.environment.set('id', 7); pm.sendRequest(pm.environment.get('base') + '/s', () => {});",
    );
    let after = after("console.log('không chạy');");
    let request = with(
        scripted("A", "/{{id}}", &[before, after]),
        "auth",
        basic("u", "p"),
    );
    let mut options = options(&server);
    options.preview = true;
    let ran = run_with(config(), collection(&[request]), options).await;
    assert_eq!(server.trail(), "");
    let ItemOutcome::Preview { request, .. } = &ran.reports()[0].outcome else {
        panic!("{:?}", ran.reports()[0].outcome);
    };
    assert_eq!(request.url.to_string(), server.url("/7"));
    assert_eq!(request.headers.get("Authorization"), Some("Basic dTpw"));
    assert!(ran.console().is_empty(), "{:?}", ran.console());
}

/// A signature may sit in the URL, so rebuilding the request needs the unsigned copy.
#[tokio::test]
async fn a_preview_also_gives_the_request_before_signing() {
    let server = Server::start();
    let before = before(
        "pm.environment.set('id', 'một 1'); \
         pm.environment.set('host', pm.environment.get('base').slice('http://'.length));",
    );
    let key = json!({"type": "apikey", "apikey": [
        {"key": "in", "value": "query"}, {"key": "key", "value": "k"}, {"key": "value", "value": "v"},
    ]});
    let item = with(scripted("A", "", &[before]), "auth", key);
    let item = with(item, "url", json!("{{host}}/a?b={{id}}"));
    let mut options = options(&server);
    options.preview = true;
    let ran = run_with(config(), collection(&[item]), options).await;
    let ItemOutcome::Preview {
        request, unsigned, ..
    } = &ran.reports()[0].outcome
    else {
        panic!("{:?}", ran.reports()[0].outcome);
    };
    assert_eq!(
        request.url.to_string(),
        server.url("/a?b=m%E1%BB%99t%201&k=v")
    );
    assert_eq!(unsigned.url.text(), format!("{}/a?b=một 1", server.host()));
    assert_eq!(unsigned.url.protocol, None);
}

#[tokio::test]
async fn files_are_read_from_the_working_folder_only() {
    let outside = folder("ngoài", &[("bí mật.txt", "BÍ MẬT")]);
    let root = folder("trong", &[("a.txt", "NỘI DUNG")]);
    let secret = outside.join("bí mật.txt");
    let secret = secret.to_str().unwrap();
    let file = |src: &str| json!({"mode": "file", "file": {"src": src}});
    let run_in = async |body: Value, allow_outside: bool| {
        let server = Server::start();
        let config = RunnerConfig::new(FileAccess {
            root: root.clone(),
            allow_outside,
            also: vec![],
        });
        let ran = run_with(config, collection(&[post("/a", body)]), options(&server)).await;
        (server.requests(), error(&ran))
    };

    let (sent, problem) = run_in(file("a.txt"), false).await;
    assert_eq!(
        (sent[0].text().as_str(), problem.as_str()),
        ("NỘI DUNG", "")
    );
    assert_eq!(sent[0].header("content-type"), Some("text/plain"));

    for (path, reason) in [(secret, "is outside"), ("không có.txt", "no such file")] {
        let (sent, problem) = run_in(file(path), false).await;
        assert!(sent.is_empty());
        assert!(problem.contains(reason), "{problem}");
    }
    let (sent, _) = run_in(file(secret), true).await;
    assert_eq!(sent[0].text(), "BÍ MẬT");

    let form = json!({"mode": "formdata", "formdata": [
        {"key": "chữ", "value": "có dấu", "type": "text"},
        {"key": "tệp", "src": "a.txt", "type": "file"},
        {"key": "tắt", "value": "x", "type": "text", "disabled": true},
    ]});
    let (sent, _) = run_in(form, false).await;
    let kind = sent[0].header("content-type").unwrap();
    let boundary = kind.strip_prefix("multipart/form-data; boundary=").unwrap();
    let text = sent[0].text();
    assert_eq!(text.matches(boundary).count(), 3, "{text}");
    assert!(text.contains("name=\"chữ\"\r\n\r\ncó dấu\r\n"), "{text}");
    assert!(
        text.contains(
            "name=\"tệp\"; filename=\"a.txt\"\r\nContent-Type: text/plain\r\n\r\nNỘI DUNG\r\n"
        ),
        "{text}"
    );
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

#[tokio::test]
async fn redirects_follow_the_settings_of_the_request() {
    let form = json!({"mode": "urlencoded", "urlencoded": [{"key": "a", "value": "1 2"}]});
    let cases = [
        (json!({}), "POST /a, GET /b, GET /c", 200),
        (
            json!({"followOriginalHttpMethod": true}),
            "POST /a, POST /b, POST /c",
            200,
        ),
        (json!({"followRedirects": false}), "POST /a", 302),
    ];
    for (settings, trail, status) in cases {
        let server = Server::start();
        server.reply("/a", Reply::new(302).header("Location", "/b"));
        server.reply("/b", Reply::new(302).header("Location", server.url("/c")));
        let source = "console.log(pm.response.code, pm.request.url.getPath(), pm.request.headers.has('Referer'));";
        let mut request = behaving(post("/a", form.clone()), settings);
        request["event"] = json!([after(source)]);
        let ran = run(&server, collection(&[request])).await;
        let sent: Vec<_> = server
            .requests()
            .iter()
            .map(|request| format!("{} {}", request.method(), request.target()))
            .collect();
        assert_eq!(sent.join(", "), trail);
        // Scripts always see the original request.
        assert_eq!(ran.console(), [format!("{status} /a false")]);
        assert_eq!(server.requests()[0].text(), "a=1%202");
    }

    let server = Server::start();
    server.reply("/a", Reply::new(302).header("Location", "/a"));
    let endless = behaving(get("A", "/a"), json!({"maxRedirects": 3}));
    let ran = run(&server, collection(&[endless])).await;
    assert_eq!(server.requests().len(), 4);
    assert!(ran.reports()[0].failed());
}

#[tokio::test]
async fn an_answer_over_the_size_limit_is_an_error() {
    let server = Server::start();
    server.reply("/a", Reply::text("x".repeat(5000)));
    for (max_body, fails) in [(4999, true), (5000, false)] {
        let config = RunnerConfig {
            max_body: Some(max_body),
            ..config()
        };
        let ran = run_with(config, collection(&[get("A", "/a")]), options(&server)).await;
        assert_eq!(
            ran.reports()[0].failed(),
            fails,
            "{max_body}: {}",
            error(&ran)
        );
    }
}

#[tokio::test]
async fn scripts_cannot_read_files_outside_the_working_folder_either() {
    let outside = folder("ngoài script", &[("khóa", "BÍ MẬT")]);
    let root = folder("trong script", &[]);
    let path = outside.join("khóa");
    let source = format!(
        "pm.request.body = {{mode: 'file', file: {{src: {}}}}};",
        json!(path.to_str().unwrap())
    );
    let server = Server::start();
    let request = item(
        "A",
        json!({"method": "POST", "url": "{{base}}/a"}),
        json!([before(&source)]),
    );
    let config = RunnerConfig::new(FileAccess::new(&root));
    let ran = run_with(config, collection(&[request]), options(&server)).await;
    assert_eq!(server.trail(), "", "{:?}", ran.console());
    assert!(error(&ran).contains("is outside"), "{}", error(&ran));
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

#[tokio::test]
async fn a_body_that_cannot_be_unpacked_is_reported() {
    let server = Server::start();
    server.reply(
        "/a",
        Reply::new(200)
            .header("Content-Encoding", "gzip")
            .body("không phải gzip"),
    );
    let ran = run(&server, collection(&[get("A", "/a")])).await;
    let warnings = ran.warnings();
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0]
            .starts_with("could not decompress the body, so the received data is kept as is: "),
        "{warnings:?}"
    );
}
