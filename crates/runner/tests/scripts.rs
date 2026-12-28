//! Scripts run at the right time, in the right order, and see the right data.

mod support;

use s1post_model::parse_scope;
use s1post_runner::{Event, ItemOutcome, Source};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{after, before, collection, get, item, run, scripted, text};

fn log(text: &str) -> String {
    format!("console.log('{text}');")
}

#[tokio::test]
async fn scripts_run_from_the_collection_down_on_both_sides_of_the_request() {
    let server = Server::start();
    let mut all = collection(&[json!({
        "name": "F",
        "event": [before(&log("F trước")), after(&log("F sau"))],
        "item": [scripted("R", "/a", &[before(&log("R trước")), after(&log("R sau"))])],
    })]);
    all["event"] = json!([before(&log("C trước")), after(&log("C sau"))]);
    let ran = run(&server, all).await;
    assert_eq!(
        ran.console(),
        ["C trước", "F trước", "R trước", "C sau", "F sau", "R sau"]
    );
    let counts = ran.reports()[0].scripts;
    assert_eq!((counts.before_request, counts.test), (3, 3));
}

#[tokio::test]
async fn variables_set_by_a_script_are_used_right_away_and_later() {
    let server = Server::start();
    let first = scripted(
        "A",
        "/{{đường}}",
        &[
            before("pm.environment.set('đường', 'a'); pm.variables.set('cục bộ', 'l');"),
            after(
                "pm.globals.set('g', pm.response.json().method); pm.collectionVariables.set('c', 2);",
            ),
        ],
    );
    let ran = run(
        &server,
        collection(&[first, get("B", "/{{cục bộ}}/{{g}}/{{c}}")]),
    )
    .await;
    assert_eq!(server.trail(), "/a /l/GET/2");
    assert_eq!(text(&ran, "environment", "đường"), "a");
    assert_eq!(text(&ran, "globals", "g"), "GET");
    assert_eq!(text(&ran, "collection", "c"), "2");
    assert!(ran.warnings().is_empty(), "{:?}", ran.warnings());
}

#[tokio::test]
async fn a_script_can_change_the_request() {
    let server = Server::start();
    let source = "pm.request.method = 'PUT';
        pm.request.url.addQueryParams('q={{x}}');
        pm.request.headers.add({ key: 'X-A', value: '{{x}}' });
        pm.request.body.update({ mode: 'raw', raw: JSON.stringify({ a: '{{x}}' }), options: { raw: { language: 'json' } } });
        pm.variables.set('x', 'é');";
    let request =
        json!({"method": "POST", "url": "{{base}}/a", "body": {"mode": "raw", "raw": "cũ"}});
    run(
        &server,
        collection(&[item("A", request, json!([before(source)]))]),
    )
    .await;
    let sent = &server.requests()[0];
    assert_eq!(sent.line, "PUT /a?q=%C3%A9 HTTP/1.1");
    assert_eq!(sent.header("X-A"), Some("é"));
    assert_eq!(sent.header("Content-Type"), Some("application/json"));
    assert_eq!(sent.text(), r#"{"a":"é"}"#);
}

/// Scripts sign bodies with `replaceIn`, so the text they get must be the text the server gets.
#[tokio::test]
async fn replace_in_gives_exactly_the_text_that_is_sent() {
    let variables = r#"[
        {"key": "dài", "value": 9704229200012345678}, {"key": "dài hơn", "value": 9007199254740993, "type": "number"},
        {"key": "số 0", "value": "007", "type": "number"}, {"key": "sai", "value": "false", "type": "boolean"},
        {"key": "đúng", "value": true}, {"key": "thực", "value": 1.0}, {"key": "rỗng", "value": null},
        {"key": "mảng", "value": [1, [2, null], 9704229200012345678]}, {"key": "mảng chữ", "value": "[1, 2]", "type": "array"},
        {"key": "object", "value": {"2": 9704229200012345678, "1": [null]}},
        {"key": "object chữ", "value": "{\"a\": 1}", "type": "object"}, {"key": "chưa có"},
        {"key": "đổi", "value": "1", "type": "number"}, {"key": "tầng", "value": "<{{dài}}>"}
    ]"#;
    let variables: Value = serde_json::from_str(variables).unwrap();
    let names = variables.as_array().unwrap().iter();
    let names = names.map(|it| format!("{{{{{}}}}}", it["key"].as_str().unwrap()));
    let body = names.collect::<Vec<_>>().join("|");
    let source = "pm.variables.set('đổi', '010'); pm.collectionVariables.set('đổi', '010'); pm.environment.set('đổi', '010');
        console.log(pm.variables.replaceIn(pm.request.body.raw));
        console.log(pm.environment.get('số 0'), pm.collectionVariables.get('số 0'), typeof pm.variables.get('dài'));";
    let request =
        json!({"method": "POST", "url": "{{base}}/a", "body": {"mode": "raw", "raw": body}});
    for scope in ["environment", "globals", "collection", "data"] {
        let server = Server::start();
        let mut options = support::options(&server);
        let mut all = collection(&[item("A", request.clone(), json!([before(source)]))]);
        let parsed = parse_scope(json!({ "values": variables }).to_string().as_bytes()).unwrap();
        match scope {
            "environment" => options.environment.values.extend(parsed.values),
            "globals" => options.globals = parsed,
            "collection" => all["variable"] = variables.clone(),
            _ => options.data = vec![parsed].into(),
        }
        let ran = support::run_with(support::config(), all, options).await;
        assert_eq!(ran.script_errors(), [""; 0], "{scope}");
        let sent = server.requests()[0].text();
        assert_eq!(ran.console()[0], sent, "{scope}");
        assert!(
            sent.contains("9704229200012345678|") && sent.contains("|007|false|"),
            "{sent}"
        );
    }
}

#[tokio::test]
async fn skipping_stops_the_remaining_scripts_but_keeps_the_next_request() {
    let server = Server::start();
    let skip = "console.log('1'); pm.execution.setNextRequest('C'); pm.execution.skipRequest(); console.log('2');";
    let mut all = collection(&[
        scripted("A", "/a", &[before(&log("3")), after(&log("4"))]),
        get("B", "/b"),
        get("C", "/c"),
    ]);
    all["event"] = json!([before(&format!(
        "if (pm.info.requestName === 'A') {{ {skip} }}"
    ))]);
    let ran = run(&server, all).await;
    assert_eq!(server.trail(), "/c");
    assert_eq!(ran.console(), ["1"]);
    assert_eq!(ran.names(), ["A", "C"]);
    assert!(matches!(ran.reports()[0].outcome, ItemOutcome::Skipped));
}

/// Scripts often log or clean up and then skip the request without waiting for the answer.
#[tokio::test]
async fn work_started_before_skipping_is_finished_and_counted() {
    let server = Server::with_replies(&json!({
        "/log": {"delay": 80}, "/c": {"delay": 80}, "/sau": {"status": 200},
    }));
    let source =
        "pm.sendRequest(pm.environment.get('base') + '/log', () => console.log('trả lời'));
        pm.sendRequest('http://127.0.0.1:1/');
        pm.execution.runRequest('C').then(() => console.log('xong C'));
        Promise.resolve().then(() => pm.sendRequest(pm.environment.get('base') + '/lạc'));
        pm.execution.skipRequest();";
    let items = [
        scripted("A", "/a", &[before(source)]),
        scripted(
            "B",
            "/sau?{{từ C}}",
            &[before("pm.execution.setNextRequest(null);")],
        ),
        scripted(
            "C",
            "/c",
            &[after(
                "console.log('trong C'); pm.environment.set('từ C', 1);",
            )],
        ),
    ];
    let ran = run(&server, collection(&items)).await;
    let mut seen: Vec<_> = server
        .requests()
        .iter()
        .map(|it| it.target().to_owned())
        .collect();
    assert_eq!(seen.pop().unwrap(), "/sau?1");
    seen.sort();
    assert_eq!(seen, ["/c", "/log"]);
    assert_eq!(ran.console(), ["trong C"]);
    let report = ran.reports()[0].clone();
    assert!(matches!(report.outcome, ItemOutcome::Skipped));
    assert_eq!((report.script_requests, report.send_failures.len()), (2, 1));
}

/// When a later script reports an undeclared variable the user must know why it vanished.
#[tokio::test]
async fn globals_lost_with_a_stopped_script_are_named() {
    let server = Server::start();
    let mut options = support::options(&server);
    options.limits.script = Some(std::time::Duration::from_millis(300));
    let items = [
        scripted("A", "/a", &[before("utils = {}; count = 1;")]),
        scripted("B", "/b", &[after("for (;;);")]),
        scripted("C", "/c", &[after("console.log(typeof utils); for (;;);")]),
    ];
    let ran = support::run_with(support::config(), collection(&items), options).await;
    assert_eq!(ran.console(), ["undefined"]);
    assert_eq!(
        ran.warnings(),
        [
            "the script environment had to be rebuilt after B/test, so later scripts no longer have these globals: utils, count"
        ]
    );
}

#[tokio::test]
async fn a_broken_script_stops_nothing_else() {
    let server = Server::start();
    let mut all = collection(&[
        scripted(
            "A",
            "/a",
            &[
                before(&log("vẫn chạy")),
                after("throw new TypeError('hỏng')"),
            ],
        ),
        get("B", "/b"),
    ]);
    all["event"] = json!([before("khongCo()")]);
    let ran = run(&server, all).await;
    assert_eq!(server.trail(), "/a /b");
    assert_eq!(ran.console(), ["vẫn chạy"]);
    assert_eq!(
        ran.script_errors(),
        [
            "C: ReferenceError: khongCo is not defined",
            "A: TypeError: hỏng",
            "C: ReferenceError: khongCo is not defined",
        ]
    );
}

#[tokio::test]
async fn tests_still_run_when_the_request_fails() {
    let server = Server::start();
    let source = "console.log(typeof pm.response, String(pm.response.code));
        pm.test('đạt', () => pm.expect(1).to.eql(1));
        pm.test('hỏng', () => pm.response.to.have.status(200));";
    // Nobody listens on port 1.
    let request = json!({"method": "GET", "url": "http://127.0.0.1:1/x"});
    let ran = run(
        &server,
        collection(&[item("A", request, json!([after(source)]))]),
    )
    .await;
    assert_eq!(ran.console(), ["object undefined"]);
    assert_eq!(ran.tests(), ["+đạt", "-hỏng"]);
    let report = ran.reports()[0].clone();
    assert!(matches!(report.outcome, ItemOutcome::Failed(_)));
    assert!(report.failed() && report.error().is_some());
}

#[tokio::test]
async fn an_async_test_is_waited_for() {
    let server = Server::start();
    let source = "pm.test('chậm', async () => {
            await new Promise((done) => setTimeout(done, 30));
            pm.expect(pm.response.code).to.equal(404);
        });
        pm.test('nhanh', () => {});";
    let ran = run(
        &server,
        collection(&[scripted("A", "/a", &[after(source)])]),
    )
    .await;
    assert_eq!(ran.tests(), ["-chậm", "+nhanh"]);
}

#[tokio::test]
async fn the_test_script_sees_what_was_really_sent() {
    let server = Server::start();
    let request = json!({
        "method": "POST",
        "url": "{{base}}/a?q={{q}}",
        "header": [{"key": "X-Q", "value": "{{q}}"}, {"key": "X-Tắt", "value": "0", "disabled": true}],
        "body": {"mode": "raw", "raw": "{\"q\": \"{{q}}\"} // ghi chú", "options": {"raw": {"language": "json"}}},
        "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "{{q}}"}]},
    });
    let source = "console.log(pm.request.url.getPathWithQuery(), pm.request.headers.get('X-Q'), pm.request.body.raw);
        console.log(pm.request.auth.parameters().get('token'), pm.request.headers.get('Authorization'));
        console.log(pm.request.headers.has('Host'), pm.request.headers.has('X-Tắt'));
        console.log(pm.request.method, pm.info.requestName, pm.info.eventName, pm.info.iteration, pm.info.iterationCount);";
    let events = json!([before("pm.variables.set('q', 'v')"), after(source)]);
    let ran = run(&server, collection(&[item("A", request, events)])).await;
    assert_eq!(
        ran.console(),
        [
            "/a?q=v v {\"q\": \"v\"} ",
            "v Bearer v",
            "true true",
            "POST A test 0 1",
        ]
    );
}

#[tokio::test]
async fn cookies_reach_scripts_and_later_requests() {
    let server = Server::start();
    server.reply(
        "/login",
        Reply::text("").header("Set-Cookie", "sid=1; Path=/; HttpOnly"),
    );
    let read = "const jar = pm.cookies.jar();
        console.log(pm.cookies.get('sid'), pm.cookies.has('x'));
        await jar.set(pm.environment.get('base'), 'thêm', 'v');
        await jar.unset(pm.environment.get('base'), 'sid');";
    let ran = run(
        &server,
        collection(&[
            scripted("A", "/login", &[]),
            scripted("B", "/b", &[after(read)]),
            get("C", "/c"),
        ]),
    )
    .await;
    assert_eq!(ran.script_errors(), [""; 0]);
    assert_eq!(ran.console(), ["1 false"]);
    let cookies: Vec<_> = server
        .requests()
        .iter()
        .map(|sent| sent.header("Cookie").map(str::to_owned))
        .collect();
    assert_eq!(cookies, [None, Some("sid=1".into()), Some("thêm=v".into())]);
}

#[tokio::test]
async fn a_refused_cookie_is_explained_once_without_its_value() {
    let server = Server::start();
    for path in ["/a", "/b"] {
        let reply = Reply::text("").header("Set-Cookie", "sid=s3cret; Domain=other.test");
        server.reply(path, reply);
    }
    let ran = run(&server, collection(&[get("A", "/a"), get("B", "/b")])).await;
    let address = server.url("");
    let host = address.trim_start_matches("http://");
    let name = host.split(':').next().unwrap();
    assert_eq!(
        ran.warnings(),
        [format!(
            "cookie \"sid\" from {host} was not saved: \"{name}\" may not set a cookie for \"other.test\""
        )]
    );
}

#[tokio::test]
async fn send_request_goes_out_as_written_and_shares_the_cookies() {
    let server = Server::start();
    server.reply("/s", Reply::text("ok").header("Set-Cookie", "s=1; Path=/"));
    let source = "const r = await pm.sendRequest({
            url: pm.environment.get('base') + '/s?v={{base}}',
            method: 'POST',
            header: { 'X-A': '1' },
            body: { mode: 'raw', raw: 'thân' },
        });
        console.log(r.code, r.text());
        pm.sendRequest('http://127.0.0.1:1/', (error, response) => console.log(error.code, String(response)));";
    let ran = run(
        &server,
        collection(&[scripted("A", "/a", &[before(source)])]),
    )
    .await;
    assert_eq!(ran.console(), ["200 ok", "ECONNREFUSED undefined"]);
    let sent = server.requests();
    assert_eq!(sent[0].line, "POST /s?v={{base}} HTTP/1.1");
    assert_eq!(
        (sent[0].header("X-A"), sent[0].text()),
        (Some("1"), "thân".into())
    );
    assert_eq!(sent[1].header("Cookie"), Some("s=1"));
    let sources: Vec<_> = ran
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Traffic { source, .. } => Some(*source),
            _ => None,
        })
        .collect();
    assert_eq!(sources, [Source::Script, Source::Script, Source::Request]);
}

#[tokio::test]
async fn a_request_run_by_a_script_counts_for_the_caller() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({"token": "t"})));
    let login = scripted(
        "Đăng nhập",
        "/login?u={{user}}",
        &[after(
            "pm.environment.set('token', pm.response.json().token);
             pm.test('đăng nhập được', () => pm.response.to.have.status(200));
             pm.execution.setNextRequest(null);",
        )],
    );
    let source =
        "const r = await pm.execution.runRequest('Đăng nhập', { variables: { user: 'an' } });
        console.log(r.code, pm.environment.get('token'), pm.variables.has('user'));";
    let main = scripted("Chính", "/main/{{token}}", &[before(source)]);
    let mut options = support::options(&server);
    options.selection = s1post_runner::Selection::Only(vec!["Chính".into()]);
    let ran = support::run_with(support::config(), collection(&[login, main]), options).await;
    assert_eq!(ran.script_errors(), [""; 0]);
    assert_eq!(server.trail(), "/login?u=an /main/t");
    assert_eq!(ran.console(), ["200 t false"]);
    assert_eq!(ran.names(), ["Chính"]);
    assert_eq!(ran.tests(), ["+đăng nhập được"]);
}

#[tokio::test]
async fn a_request_that_runs_itself_does_not_go_on_forever() {
    let server = Server::start();
    let source = "await pm.execution.runRequest('A');";
    let ran = run(
        &server,
        collection(&[scripted("A", "/a", &[before(source)])]),
    )
    .await;
    let errors = ran.script_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("nested more than 10 levels"),
        "{errors:?}"
    );
}

#[tokio::test]
async fn the_page_drawn_by_one_script_survives_the_next_script() {
    let server = Server::start();
    let draw = |text: &str| {
        after(&format!(
            "pm.visualizer.set('<b>{{{{a}}}}</b>', {{a: '{text}'}});"
        ))
    };
    for (own, expected) in [(after("1;"), "chung"), (draw("riêng"), "riêng")] {
        let mut all = collection(&[scripted("A", "/a", &[own])]);
        all["event"] = json!([draw("chung")]);
        let ran = run(&server, all).await;
        let page = ran.reports()[0].visualizer.clone().unwrap();
        assert!(format!("{page:?}").contains(expected), "{page:?}");
    }
}
