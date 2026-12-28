//! Functions, questions, files and responses of other requests work right inside `{{…}}`.

mod support;

use std::{
    fs,
    sync::{Arc, Mutex},
    time::SystemTime,
};

use async_trait::async_trait;
use s1post_core::Headers;
use s1post_model::Collection;
use s1post_runner::{
    Answer, Errand, Event, FileAccess, ItemOutcome, ItemReport, RunOptions, RunnerConfig,
    SavedRequests, Selection, Source, questions,
};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{Ran, after, before, collection, config, get, options, run, run_with, scripted};

fn with_header(mut item: Value, value: &str) -> Value {
    item["request"]["header"] = json!([{"key": "X", "value": value}]);
    item
}

fn sent(server: &Server) -> Vec<String> {
    let all = server.requests();
    let values = all
        .iter()
        .map(|one| one.header("X").unwrap_or("").to_owned());
    values.collect()
}

fn error(ran: &Ran) -> String {
    let report = ran.reports()[0].clone();
    assert!(
        matches!(report.outcome, ItemOutcome::NotSent(_)),
        "{:?}",
        report.outcome
    );
    report.error().unwrap()
}

fn setting(server: &Server, values: &[(&str, &str)]) -> RunOptions {
    let mut options = options(server);
    for (name, value) in values {
        options.environment.set(*name, *value);
    }
    options
}

#[tokio::test]
async fn functions_work_in_every_part_of_a_request() {
    let server = Server::start();
    let mut item = with_header(
        get("A", "/{{tên | url}}?q={{tên | hex}}"),
        "{{câu|hmacSha256(khóa)|hex}}",
    );
    item["request"]["method"] = "POST".into();
    item["request"]["body"] =
        json!({"mode": "raw", "raw": "{\"a\": {{tên | json}}, \"b\": \"{{a|b}}\"}"});
    item["request"]["auth"] =
        json!({"type": "bearer", "bearer": [{"key": "token", "value": "{{ghép | base64}}"}]});
    let options = setting(
        &server,
        &[
            ("tên", "Bình \"Nguyễn\""),
            ("câu", "The quick brown fox jumps over the lazy dog"),
            ("khóa", "key"),
            ("ghép", "{{người}}:{{mật khẩu}}"),
            ("người", "an"),
            ("mật khẩu", "bí mật"),
            ("a|b", "tên có dấu gạch"),
        ],
    );
    let ran = run_with(config(), collection(&[item]), options).await;
    assert_eq!(ran.warnings(), Vec::<&str>::new());
    let request = &server.requests()[0];
    assert!(
        request
            .target()
            .starts_with("/B%C3%ACnh%20%22Nguy%E1%BB%85n%22?q=42c3ac"),
        "{}",
        request.target()
    );
    assert_eq!(
        request.header("X"),
        Some("f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8")
    );
    assert_eq!(
        request.text(),
        "{\"a\": \"Bình \\\"Nguyễn\\\"\", \"b\": \"tên có dấu gạch\"}"
    );
    assert_eq!(
        request.header("Authorization"),
        Some("Bearer YW46YsOtIG3huq10")
    );
}

#[tokio::test]
async fn a_broken_expression_stops_the_request_and_says_why() {
    let server = Server::start();
    for (text, reason) in [
        ("{{tên | sha265}}", "there is no function named sha265"),
        ("{{tên | unbase64}}", "is not Base64"),
        ("{{$file('./không-có.txt')}}", "no such file"),
        ("{{$file('/etc/hosts')}}", "/etc/hosts"),
        ("{{vòng | hex}}", "refers back to itself"),
        (
            "{{$response('Không có', '$.a')}}",
            "there is no response of Không có yet",
        ),
        ("{{$response('Không có', '$.a', 'auto')}}", "is named"),
    ] {
        let item = with_header(get("A", "/"), text);
        let options = setting(
            &server,
            &[("tên", "không phải!"), ("vòng", "{{vòng | hex}}")],
        );
        let ran = run_with(config(), collection(&[item]), options).await;
        let error = error(&ran);
        assert!(
            error.contains(reason) && error.contains(text),
            "{text}: {error}"
        );
    }
    assert_eq!(server.trail(), "");

    // A part that is not sent blocks nothing.
    let mut item = with_header(get("A", "/ok"), "{{tên | sha265}}");
    item["request"]["header"][0]["disabled"] = true.into();
    run(&server, collection(&[item])).await;
    assert_eq!(server.trail(), "/ok");
}

#[tokio::test]
async fn a_missing_variable_inside_an_expression_is_reported_by_its_own_name() {
    let server = Server::start();
    let item = with_header(get("A", "/"), "{{lạ | base64}} {{ghép | hex}} {{?Mã OTP}}");
    let options = setting(&server, &[("ghép", "{{sâu}}")]);
    let ran = run_with(config(), collection(&[item]), options).await;
    assert_eq!(
        ran.warnings(),
        ["undeclared variables: lạ, sâu", "unanswered: Mã OTP"]
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn text_from_outside_is_never_read_as_a_variable() {
    let server = Server::start();
    server.reply(
        "/evil",
        Reply::json(&json!({"token": "{{{mật khẩu}}} {{mật khẩu}}"})),
    );
    let items = [
        get("Kẻ xấu", "/evil"),
        with_header(get("B", "/b"), "{{$response('Kẻ xấu', '$.token')}}"),
        with_header(get("C", "/c"), "{{mã | unbase64}}"),
    ];
    let options = setting(
        &server,
        &[("mật khẩu", "hunter2"), ("mã", "e3tt4bqtdCBraOG6qXV9fQ==")],
    );
    let ran = run_with(config(), collection(&items), options).await;
    assert_eq!(ran.warnings(), Vec::<&str>::new());
    let seen = sent(&server);
    assert!(
        seen.iter().all(|value| !value.contains("hunter2")),
        "{seen:?}"
    );
    assert!(seen[1].starts_with("{{{m"), "{seen:?}");
}

#[tokio::test]
async fn a_file_next_to_the_workspace_can_be_read() {
    let server = Server::start();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("khóa.txt"), "abc").unwrap();
    let config = RunnerConfig::new(FileAccess::new(dir.path()));
    let item = with_header(
        get("A", "/"),
        "{{$file('./khóa.txt')}} {{$file('khóa.txt') | sha1}}",
    );
    run_with(config, collection(&[item]), options(&server)).await;
    assert_eq!(
        sent(&server),
        ["abc a9993e364706816aba3e25717850c26c9cd0d89d"]
    );
}

#[tokio::test]
async fn answers_fill_the_questions() {
    let server = Server::start();
    let item = with_header(
        get("A", "/"),
        "{{?Mã OTP}} {{?Kho|HN|SG}} {{?Trang=7}} {{?*Mật khẩu | base64}} {{gián tiếp}}",
    );
    let mut options = setting(&server, &[("gián tiếp", "{{?Mã OTP}}!"), ("?Kho", "SG")]);
    options.answers = [("Mã OTP", "123456"), ("Mật khẩu", "abc")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .into();
    let ran = run_with(
        config(),
        collection(std::slice::from_ref(&item)),
        options.clone(),
    )
    .await;
    assert_eq!(ran.warnings(), Vec::<&str>::new());
    assert_eq!(sent(&server), ["123456 SG 7 YWJj 123456!"]);

    // A preview does not fill in defaults: the user has not confirmed them.
    options.preview = true;
    let ran = run_with(config(), collection(&[item]), options).await;
    assert_eq!(ran.warnings(), ["unanswered: Trang"]);
}

#[tokio::test]
async fn questions_are_gathered_from_everything_that_will_be_sent() {
    let server = Server::start();
    let mut second = get(
        "B",
        "/{{?Chung}}/{{$response('Đăng nhập', '$.token', 'auto')}}",
    );
    second["request"]["body"] = json!({"mode": "raw", "raw": "{{?Trong body=1}}"});
    let items = [
        with_header(get("Đăng nhập", "/login"), "{{?*Mật khẩu}} {{?Mã OTP}}"),
        with_header(second, "{{gián tiếp}} {{?Mã OTP}}"),
        get("Không chọn", "/{{?Thừa}}"),
    ];
    let mut tree = collection(&items);
    tree["auth"] =
        json!({"type": "bearer", "bearer": [{"key": "token", "value": "{{?Token|a|b}}"}]});
    let tree = Collection::from_value(&tree).unwrap();
    let mut options = setting(&server, &[("gián tiếp", "{{?Ẩn}}")]);
    options.selection = Selection::Only(vec!["B".into()]);
    let files = FileAccess::new(".");
    let found = questions(&tree, &options, &files).unwrap();
    let names: Vec<_> = found.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(
        names,
        ["Chung", "Mã OTP", "Ẩn", "Trong body", "Token", "Mật khẩu"]
    );
    assert_eq!(found[3].default.as_deref(), Some("1"));
    assert_eq!(found[4].options, ["a", "b"]);
    assert!(found[5].masked);

    options.answers.insert("Chung".into(), "x".into());
    assert_eq!(questions(&tree, &options, &files).unwrap().len(), 5);
}

fn token(value: &str) -> Reply {
    Reply::json(
        &json!({"user": {"token": value, "id": 9_007_199_254_740_993_u64}, "tags": ["a", "b"]}),
    )
    .header("X-Trang", "2")
}

#[tokio::test]
async fn a_response_from_the_same_run_is_used_as_is() {
    let server = Server::start();
    server.reply("/login", token("t1"));
    let items = [
        get("Đăng nhập", "/login"),
        with_header(
            get("B", "/b"),
            "{{$response('Đăng nhập', '$.user.token')}} {{$response('Đăng nhập', '$.user.id')}} \
             {{$response('Đăng nhập', '$.tags[*]')}} {{$response('Đăng nhập', 'header:x-trang')}} \
             {{$response('Đăng nhập', '$.tags')}}",
        ),
        with_header(get("C", "/c"), "{{$response('Đăng nhập', '$.lạ')}}"),
    ];
    let ran = run(&server, collection(&items)).await;
    assert_eq!(sent(&server)[1], "t1 9007199254740993 a 2 [\"a\",\"b\"]");
    let last = ran.reports()[2].error().unwrap();
    assert!(
        last.contains("the response of Đăng nhập (status 200) has nothing at $.lạ"),
        "{last}"
    );
}

#[tokio::test]
async fn the_other_request_is_sent_first_when_allowed() {
    let server = Server::start();
    server.reply("/login", token("t1"));
    let login = scripted(
        "Đăng nhập",
        "/login",
        &[
            before("pm.variables.set('riêng', 1);"),
            after(
                "pm.environment.set('đã đăng nhập', 'rồi'); pm.test('có token', () => pm.response.to.have.status(200));",
            ),
        ],
    );
    let use_it = "{{$response('Đăng nhập', '$.user.token', 'auto')}} {{$response('Đăng nhập', '$.user.id', 'auto')}} {{đã đăng nhập}}";
    let items = [
        login,
        with_header(get("B", "/b"), use_it),
        with_header(get("C", "/c"), use_it),
    ];
    let mut chosen = options(&server);
    chosen.selection = Selection::Only(vec!["B".into(), "C".into()]);
    let ran = run_with(config(), collection(&items), chosen.clone()).await;
    assert_eq!(server.trail(), "/login /b /c", "one sign-in is enough");
    assert_eq!(sent(&server)[1], "t1 9007199254740993 rồi");
    assert_eq!(ran.tests(), ["+có token"]);
    let sources: Vec<Source> = ran
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Traffic { source, .. } => Some(*source),
            _ => None,
        })
        .collect();
    assert_eq!(sources, [Source::Nested, Source::Request, Source::Request]);
    assert!(ran.outcome.scopes.local.get("riêng").is_none());

    chosen.preview = true;
    let ran = run_with(config(), collection(&items), chosen).await;
    assert_eq!(server.requests().len(), 3, "a preview sends nothing");
    assert!(
        ran.warnings()[0].contains("sends Đăng nhập first"),
        "{:?}",
        ran.warnings()
    );
}

#[tokio::test]
async fn requests_waiting_for_each_other_stop_with_a_reason() {
    let server = Server::start();
    let items = [
        with_header(get("A", "/a"), "{{$response('B', '$.x', 'auto')}}"),
        with_header(get("B", "/b"), "{{$response('A', '$.x', 'auto')}}"),
        with_header(get("C", "/c"), "{{$response('C', '$.x', 'always')}}"),
    ];
    let ran = run(&server, collection(&items)).await;
    assert_eq!(server.trail(), "");
    for report in ran.reports() {
        let reason = report.error().unwrap();
        assert!(reason.contains("neither can be sent first"), "{reason}");
    }
}

/// Each level of waiting costs stack, and overflowing it takes down the app.
#[tokio::test]
async fn a_long_chain_of_requests_stops_before_it_can_crash() {
    let chain = |length: usize| -> Vec<Value> {
        (0..length)
            .map(|at| {
                let next = format!("{{{{$response('R{}', '$.v', 'auto')}}}}", at + 1);
                let item = get(&format!("R{at}"), &format!("/{at}"));
                if at + 1 == length {
                    item
                } else {
                    with_header(item, &next)
                }
            })
            .collect()
    };
    for (length, is_sent) in [(10, true), (11, false), (200, false)] {
        let server = Server::start();
        for at in 0..length {
            server.reply(&format!("/{at}"), Reply::json(&json!({"v": at})));
        }
        let mut options = options(&server);
        options.selection = Selection::Only(vec!["R0".into()]);
        let ran = run_with(config(), collection(&chain(length)), options).await;
        assert_eq!(server.requests().len(), if is_sent { length } else { 0 });
        if !is_sent {
            assert!(
                error(&ran).contains("waiting on each other more than 10 levels"),
                "{}",
                error(&ran)
            );
        }
    }
}

#[tokio::test]
async fn a_failed_login_explains_itself() {
    let server = Server::start();
    server.reply(
        "/login",
        Reply::json(&json!({"error": "sai mật khẩu"})).status(401),
    );
    let items = [
        get("Đăng nhập", "/login"),
        with_header(
            get("B", "/b"),
            "{{$response('Đăng nhập', '$.token', 'auto')}}",
        ),
    ];
    let mut options = options(&server);
    options.selection = Selection::Only(vec!["B".into()]);
    let ran = run_with(config(), collection(&items), options).await;
    let reason = error(&ran);
    assert!(reason.contains("status 401"), "{reason}");
    assert_eq!(server.trail(), "/login");
}

/// Another collection, really sent to the same server.
#[derive(Debug)]
struct Elsewhere {
    options: RunOptions,
    asked: Mutex<Vec<Errand>>,
}

#[async_trait]
impl SavedRequests for Elsewhere {
    async fn latest(&self, request: &str) -> Result<Option<Answer>, String> {
        Ok((request == "Kho khác").then(|| Answer {
            at: SystemTime::UNIX_EPOCH,
            status: 200,
            headers: Headers::default(),
            body: "{\"v\": \"cũ\"}".into(),
        }))
    }

    async fn send(&self, request: &str, errand: Errand) -> Result<Arc<ItemReport>, String> {
        self.asked.lock().unwrap().push(errand);
        let options = self.options.clone();
        let ran = run_with(config(), collection(&[get(request, "/khac")]), options).await;
        Ok(ran.reports()[0].clone())
    }
}

#[tokio::test]
async fn older_answers_come_from_outside_the_run() {
    let server = Server::start();
    server.reply("/khac", Reply::json(&json!({"v": "mới từ Kho khác"})));
    let mut item = with_header(
        get("A", "/"),
        "{{$response('Kho khác', '$.v')}} {{$response('Kho khác', '$.v', '15m') | url}}",
    );
    item["id"] = "a".into();
    let elsewhere = Arc::new(Elsewhere {
        options: options(&server),
        asked: Mutex::default(),
    });
    let mut options = options(&server);
    options.saved_requests = Some(elsewhere.clone());
    options.errand.waiting = vec!["ngoài".into()];
    run_with(config(), collection(&[item]), options).await;
    assert_eq!(server.trail(), "/khac /");
    assert!(sent(&server)[1].ends_with(" m%E1%BB%9Bi%20t%E1%BB%AB%20Kho%20kh%C3%A1c"));
    let asked = elsewhere.asked.lock().unwrap();
    assert_eq!(
        asked[0].waiting,
        ["ngoài", "a"],
        "it must know who is waiting"
    );
    assert!(!asked[0].for_token);
}

#[tokio::test]
async fn two_requests_with_one_name_are_told_apart_by_id() {
    let server = Server::start();
    let named = |id: &str, path: &str| {
        let mut item = get("Trùng", path);
        item["id"] = id.into();
        item
    };
    server.reply("/1", Reply::json(&json!({"v": "một"})));
    server.reply("/2", Reply::json(&json!({"v": "hai"})));
    let items = [
        named("0198aaaa-1", "/1"),
        named("0198bbbb-2", "/2"),
        with_header(
            get("Đủ", "/đủ"),
            "{{$response('Tên cũ #0198aaaa', '$.v') | hex}}",
        ),
        with_header(get("Thiếu", "/thiếu"), "{{$response('Trùng', '$.v')}}"),
    ];
    let ran = run(&server, collection(&items)).await;
    assert_eq!(sent(&server)[2], "6de1bb9974");
    let reason = ran.reports()[3].error().unwrap();
    assert!(
        reason.contains("several requests are named \"Trùng\""),
        "{reason}"
    );
}
