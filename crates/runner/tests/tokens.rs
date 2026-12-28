//! Fetching, refreshing and sharing tokens, counted by the requests the server receives.

mod support;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use s1post_model::Collection;
use s1post_oauth::Token;
use s1post_runner::{
    Event, ItemOutcome, Listener, Parallel, RunOptions, Runner, Selection, Source, TokenInfo,
    TokenStore, Tokens, hops,
};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{
    Ran, after, before, collection, config, get, options, run, run_with, scripted, text,
};

fn auth(kind: &str, params: &Value) -> Value {
    let params = params.as_object().unwrap().iter();
    let params: Vec<_> = params
        .map(|(key, value)| json!({ "key": key, "value": value }))
        .collect();
    json!({ "type": kind, kind: params })
}

fn client(extra: Value) -> Value {
    let mut params = json!({
        "grant_type": "client_credentials", "accessTokenUrl": "{{base}}/token",
        "clientId": "ứng dụng", "clientSecret": "b1mat-cua-app", "scope": "đọc",
    });
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    auth("oauth2", &params)
}

fn with(mut item: Value, auth: Value) -> Value {
    item["request"]["auth"] = auth;
    item
}

fn token(value: &str, life: u32) -> Reply {
    Reply::json(&json!({ "access_token": value, "token_type": "bearer", "expires_in": life }))
}

fn status(status: u16) -> Reply {
    Reply::text("").status(status)
}

/// The Authorization header of each request to this path.
fn sent(server: &Server, path: &str) -> Vec<String> {
    let requests = server
        .requests()
        .into_iter()
        .filter(|it| it.target() == path);
    requests
        .map(|it| it.header("authorization").unwrap_or("không").to_owned())
        .collect()
}

fn reason(ran: &Ran) -> String {
    let reports = ran.reports();
    match &reports.last().unwrap().outcome {
        ItemOutcome::NotSent(reason) => reason.clone(),
        other => panic!("{other:?}"),
    }
}

fn with_header(mut item: Value, value: &str) -> Value {
    item["request"]["header"] = json!([{"key": "X-Token", "value": value}]);
    item
}

#[tokio::test]
async fn a_missing_token_is_fetched_once_for_the_whole_run() {
    let server = Server::start();
    server.reply("/token", token("t1", 3600));
    let mut all = collection(&[get("A", "/a"), get("B", "/b")]);
    all["auth"] = client(json!({}));
    let ran = run(&server, all).await;
    assert_eq!(server.trail(), "/token /a /b");
    assert_eq!(sent(&server, "/b"), ["Bearer t1"]);
    assert_eq!(
        server.requests()[0].text(),
        "grant_type=client_credentials&scope=%C4%91%E1%BB%8Dc"
    );
    let sources: Vec<_> = ran
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Traffic { source, .. } => Some(*source),
            _ => None,
        })
        .collect();
    assert_eq!(sources, [Source::Token, Source::Request, Source::Request]);
}

#[tokio::test]
async fn an_error_from_the_provider_stops_the_request_and_says_why() {
    let server = Server::start();
    let refused = json!({ "error": "invalid_client", "error_description": "Sai khóa" });
    server.reply("/token", Reply::json(&refused).status(401));
    let ran = run(
        &server,
        collection(&[with(get("A", "/a"), client(json!({})))]),
    )
    .await;
    let reason = reason(&ran);
    assert!(
        reason.starts_with(
            "could not get a token: the provider returned the error invalid_client: Sai khóa"
        ),
        "{reason}"
    );
    assert_eq!(server.trail(), "/token");
}

#[tokio::test]
async fn a_kind_that_needs_a_person_asks_for_a_login() {
    let server = Server::start();
    let params = json!({
        "grant_type": "authorization_code", "authUrl": "{{base}}/login", "accessTokenUrl": "{{base}}/token", "clientId": "a",
    });
    let ran = run(
        &server,
        collection(&[with(get("A", "/a"), auth("oauth2", &params))]),
    )
    .await;
    assert!(
        reason(&ran).starts_with("sign-in required: Authorization Code auth"),
        "{}",
        reason(&ran)
    );
    assert_eq!(server.trail(), "");
}

#[tokio::test]
async fn a_pasted_token_is_used_as_it_is() {
    let server = Server::start();
    let pasted = client(json!({ "accessToken": "dan-san" }));
    run(&server, collection(&[with(get("A", "/a"), pasted)])).await;
    assert_eq!(server.trail(), "/a");
    assert_eq!(sent(&server, "/a"), ["Bearer dan-san"]);
}

#[tokio::test]
async fn a_pasted_token_the_server_refuses_gives_way_to_a_new_one() {
    let server = Server::start();
    server.reply("/token", token("moi", 60));
    server.reply("/a", status(401));
    server.reply("/a", status(200));
    let pasted = client(json!({ "accessToken": "dan-san" }));
    run(&server, collection(&[with(get("A", "/a"), pasted)])).await;
    assert_eq!(server.trail(), "/a /token /a");
    assert_eq!(sent(&server, "/a"), ["Bearer dan-san", "Bearer moi"]);
}

/// A store holding one token, to test what happens after signing in.
struct Kept(Arc<Mutex<Option<Token>>>);

impl TokenStore for Kept {
    fn load(&self, _: &str) -> Result<Option<Token>, String> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn save(&self, _: &TokenInfo, token: &Token) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(token.clone());
        Ok(())
    }
}

fn logged_in(extra: Value) -> Value {
    let mut params = json!({
        "grant_type": "authorization_code_with_pkce", "authUrl": "{{base}}/login",
        "accessTokenUrl": "{{base}}/token", "clientId": "a",
    });
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    auth("oauth2", &params)
}

fn keep(token: Token) -> (Arc<Mutex<Option<Token>>>, Arc<Tokens>) {
    let kept = Arc::new(Mutex::new(Some(token)));
    (kept.clone(), Arc::new(Tokens::new(Kept(kept))))
}

fn old(expires_at: Option<i64>) -> Token {
    Token {
        access: "cu".into(),
        refresh: Some("r1".into()),
        expires_at,
        ..Token::default()
    }
}

struct Silent;

impl Listener for Silent {
    fn on(&self, _: &Event) {}
}

#[tokio::test]
async fn twenty_requests_refresh_an_expired_token_once() {
    let server = Server::start();
    let renewed = json!({ "access_token": "moi", "refresh_token": "r2", "expires_in": 60 });
    server.reply(
        "/token",
        Reply::json(&renewed).delay(Duration::from_millis(80)),
    );
    let (kept, tokens) = keep(old(Some(1)));
    let mut config = config();
    config.tokens = tokens;
    let runner = Runner::new(config).unwrap();
    let all = collection(&[with(get("A", "/a"), logged_in(json!({})))]);
    let all = Collection::from_value(&all).unwrap();
    let runs = (0..20).map(|_| {
        let (runner, all, options) = (runner.clone(), all.clone(), options(&server));
        tokio::spawn(async move { runner.run(&all, options, Arc::new(Silent)).await.unwrap() })
    });
    for run in runs.collect::<Vec<_>>() {
        run.await.unwrap();
    }
    let asked: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|it| it.target() == "/token")
        .collect();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].text(),
        "grant_type=refresh_token&refresh_token=r1&client_id=a"
    );
    assert_eq!(sent(&server, "/a"), vec!["Bearer moi"; 20]);
    let token = kept.lock().unwrap().clone().unwrap();
    assert_eq!(token.refresh.as_deref(), Some("r2"));
}

#[tokio::test]
async fn a_short_lived_token_is_still_shared_by_those_who_waited() {
    let server = Server::start();
    server.reply("/token", token("ngan", 5).delay(Duration::from_millis(80)));
    server.reply("/token", token("thua", 5));
    let runner = Runner::new(config()).unwrap();
    let all = collection(&[with(get("A", "/a"), client(json!({})))]);
    let all = Collection::from_value(&all).unwrap();
    let runs = (0..20).map(|_| {
        let (runner, all, options) = (runner.clone(), all.clone(), options(&server));
        tokio::spawn(async move { runner.run(&all, options, Arc::new(Silent)).await.unwrap() })
    });
    for run in runs.collect::<Vec<_>>() {
        run.await.unwrap();
    }
    assert_eq!(sent(&server, "/a"), vec!["Bearer ngan"; 20]);
}

#[tokio::test]
async fn twenty_requests_share_one_refusal() {
    let server = Server::start();
    let refused = Reply::json(&json!({ "error": "invalid_client" })).status(401);
    server.reply("/token", refused.delay(Duration::from_millis(80)));
    let runner = Runner::new(config()).unwrap();
    let all = collection(&[with(get("A", "/a"), client(json!({})))]);
    let all = Collection::from_value(&all).unwrap();
    let runs = (0..20).map(|_| {
        let (runner, all, options) = (runner.clone(), all.clone(), options(&server));
        tokio::spawn(async move { runner.run(&all, options, Arc::new(Silent)).await.unwrap() })
    });
    for run in runs.collect::<Vec<_>>() {
        run.await.unwrap();
    }
    assert_eq!(server.trail(), "/token");
}

async fn run_kept(server: &Server, token: Token, auth: Value) -> Ran {
    let mut config = config();
    config.tokens = keep(token).1;
    run_with(
        config,
        collection(&[with(get("A", "/a"), auth)]),
        options(server),
    )
    .await
}

#[tokio::test]
async fn a_refused_token_is_replaced_and_the_request_sent_again_once() {
    let server = Server::start();
    server.reply("/token", token("moi", 60));
    server.reply("/a", status(401));
    run_kept(&server, old(None), logged_in(json!({}))).await;
    assert_eq!(server.trail(), "/a /token /a");
    assert_eq!(sent(&server, "/a"), ["Bearer cu", "Bearer moi"]);
}

#[tokio::test]
async fn retrying_and_refreshing_can_be_turned_off() {
    for (token, extra) in [
        (old(None), json!({ "disableRetryRequest": true })),
        (old(Some(1)), json!({ "autoRefresh": false })),
    ] {
        let server = Server::start();
        server.reply("/a", status(401));
        run_kept(&server, token, logged_in(extra)).await;
        assert_eq!(server.trail(), "/a");
    }
}

#[tokio::test]
async fn a_refusal_after_a_redirect_is_not_about_our_token() {
    let server = Server::start();
    server.reply("/a", status(302).header("Location", "/b"));
    server.reply("/b", status(401));
    run_kept(&server, old(None), logged_in(json!({}))).await;
    assert_eq!(server.trail(), "/a /b");
}

#[tokio::test]
async fn a_dead_refresh_token_asks_for_a_login() {
    let server = Server::start();
    server.reply(
        "/token",
        Reply::json(&json!({ "error": "invalid_grant" })).status(400),
    );
    let ran = run_kept(&server, old(Some(1)), logged_in(json!({}))).await;
    let reason = reason(&ran);
    assert!(
        reason.starts_with("sign-in required: the token has expired")
            && reason.contains("invalid_grant"),
        "{reason}"
    );
    assert_eq!(server.trail(), "/token");
}

#[tokio::test]
async fn a_live_token_the_server_refuses_is_not_called_expired() {
    let server = Server::start();
    let dead = json!({ "error": "invalid_grant" });
    server.reply("/token", Reply::json(&dead).status(400));
    server.reply("/a", status(401));
    let ran = run_kept(&server, old(None), logged_in(json!({}))).await;
    let warnings: Vec<_> = ran
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Warning { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let [warning] = warnings[..] else {
        panic!("{warnings:?}")
    };
    assert!(warning.contains("could not refresh the token"), "{warning}");
    assert!(!warning.contains("the token has expired"), "{warning}");
}

#[tokio::test]
async fn an_id_token_can_be_sent_instead() {
    let server = Server::start();
    let token = Token {
        access: "a".into(),
        id: Some("ma-id".into()),
        ..Token::default()
    };
    run_kept(
        &server,
        token.clone(),
        logged_in(json!({ "useTokenType": "id_token", "headerPrefix": "JWT" })),
    )
    .await;
    assert_eq!(sent(&server, "/a"), ["JWT ma-id"]);
    let none = Token { id: None, ..token };
    let ran = run_kept(
        &server,
        none,
        logged_in(json!({ "useTokenType": "id_token" })),
    )
    .await;
    assert!(reason(&ran).contains("Add openid to the scope"));
}

#[tokio::test]
async fn a_preview_never_calls_the_provider() {
    let server = Server::start();
    let login = auth("loginRequest", &json!({ "request": "l", "path": "$.t" }));
    let mut all = collection(&[
        with(get("A", "/a"), client(json!({}))),
        with(get("B", "/b"), login),
    ]);
    all["item"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "l", "name": "Vào", "request": "{{base}}/vao" }));
    let options = RunOptions {
        preview: true,
        selection: Selection::Only(vec!["A".into(), "B".into()]),
        ..options(&server)
    };
    let ran = run_with(config(), all, options).await;
    assert_eq!(server.trail(), "");
    let reports = ran.reports();
    assert!(
        reports
            .iter()
            .all(|it| matches!(it.outcome, ItemOutcome::Preview { .. }))
    );
    assert!(reports[0].warnings[0].contains("the app will get one when sending"));
    assert!(reports[1].warnings[0].contains("will run the login request when sending"));
}

fn sign_in(path: &str, extra: Value) -> Value {
    let mut params = json!({ "request": "vao", "path": path });
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    auth("loginRequest", &params)
}

/// The login request sits in the same collection and also inherits its shared auth.
fn with_login(shared: Value, items: &[Value], events: Value) -> Value {
    let mut login = json!({
        "id": "vao", "name": "Đăng nhập",
        "request": { "method": "POST", "url": "{{base}}/vao", "body": { "mode": "raw", "raw": "{}" } },
    });
    login["event"] = events;
    let mut all = collection(items);
    all["item"].as_array_mut().unwrap().push(login);
    all["auth"] = shared;
    all
}

fn only(names: &[&str], server: &Server) -> RunOptions {
    let names = names.iter().map(|name| (*name).to_owned()).collect();
    RunOptions {
        selection: Selection::InOrder(names),
        ..options(server)
    }
}

#[tokio::test]
async fn a_saved_request_can_do_the_login() {
    let server = Server::start();
    let answer = json!({ "data": { "token": "Mã-1" }, "expiresAt": "2999-01-01T00:00:00Z" });
    server.reply("/vao", Reply::json(&answer));
    let auth = sign_in(
        "$.data.token",
        json!({ "lifetime": "field", "expiresPath": "$.expiresAt" }),
    );
    let keep = after("pm.environment.set('nguoi', 'An');");
    let all = with_login(auth, &[get("A", "/a"), get("B", "/b")], json!([keep]));
    let ran = run_with(config(), all, only(&["A", "B", "Đăng nhập"], &server)).await;
    assert_eq!(server.trail(), "/vao /a /b /vao");
    assert_eq!(sent(&server, "/b"), ["Bearer Mã-1"]);
    assert_eq!(sent(&server, "/vao"), ["không", "không"]);
    assert_eq!(text(&ran, "environment", "nguoi"), "An");
    let login = ran.events.iter().find_map(|event| match event {
        Event::Traffic {
            source: Source::Token,
            result,
            ..
        } => Some(hops(result).len()),
        _ => None,
    });
    assert_eq!(login, Some(1));
}

#[tokio::test]
async fn the_value_can_come_from_a_header_or_a_cookie_and_go_elsewhere() {
    let server = Server::start();
    server.reply(
        "/vao",
        status(200)
            .header("X-Auth", "h1")
            .header("Set-Cookie", "sid=c1; Path=/")
            .header("Set-Cookie", "khac=2"),
    );
    let header = sign_in(
        "x-auth",
        json!({ "source": "header", "headerName": "X-Phien", "headerPrefix": "" }),
    );
    let cookie = sign_in(
        "sid",
        json!({ "source": "cookie", "addTokenTo": "queryParams", "queryName": "s" }),
    );
    let all = with_login(
        Value::Null,
        &[with(get("A", "/a"), header), with(get("B", "/b"), cookie)],
        json!([]),
    );
    run_with(config(), all, only(&["A", "B"], &server)).await;
    let requests = server.requests();
    assert_eq!(requests[1].header("x-phien"), Some("h1"));
    assert_eq!(requests[3].target(), "/b?s=c1");
}

#[tokio::test]
async fn a_refused_login_value_is_fetched_again_once() {
    let server = Server::start();
    server.reply("/vao", Reply::json(&json!({ "t": 1 })));
    server.reply("/vao", Reply::json(&json!({ "t": 2 })));
    server.reply("/a", status(401));
    let all = with_login(sign_in("$.t", json!({})), &[get("A", "/a")], json!([]));
    run_with(config(), all, only(&["A"], &server)).await;
    assert_eq!(server.trail(), "/vao /a /vao /a");
    assert_eq!(sent(&server, "/a"), ["Bearer 1", "Bearer 2"]);
}

#[tokio::test]
async fn a_login_that_cannot_work_says_why() {
    let server = Server::start();
    server.reply("/vao", Reply::json(&json!({ "t": { "a": 1 } })));
    let fails = async |auth: Value, all: fn(Value) -> Value| {
        reason(&run_with(config(), all(auth), only(&["A"], &server)).await)
    };
    let usual = |auth: Value| with_login(auth, &[get("A", "/a")], json!([]));
    let missing = fails(sign_in("$.t", json!({})), usual).await;
    assert!(
        missing.contains("\"Đăng nhập\": there is no value at $.t"),
        "{missing}"
    );
    let bad = fails(sign_in("$.[", json!({})), usual).await;
    assert!(bad.contains("the JSONPath $.[ is not valid"), "{bad}");
    let blank = fails(auth("loginRequest", &json!({})), usual).await;
    assert!(blank.contains("no login request is selected"), "{blank}");
    let gone = fails(
        auth("loginRequest", &json!({ "request": "mất", "path": "$" })),
        usual,
    )
    .await;
    assert!(gone.contains("that request is not in"), "{gone}");
    server.reply("/vao", Reply::text("lỗi").status(500));
    let broken = fails(sign_in("$.t", json!({})), usual).await;
    assert!(
        broken.contains("the server returned status 500"),
        "{broken}"
    );
}

#[tokio::test]
async fn a_login_that_needs_itself_is_stopped() {
    let server = Server::start();
    // Signing in needs B, and B needs signing in.
    let needs = |id: &str| auth("loginRequest", &json!({ "request": id, "path": "$.t" }));
    let all = |own: Value, b: Value| {
        let mut all = with_login(
            Value::Null,
            &[with(get("A", "/a"), needs("vao")), with(get("B", "/b"), b)],
            json!([]),
        );
        all["item"][1]["id"] = "b".into();
        all["item"][2]["request"]["auth"] = own;
        all
    };
    let ran = run_with(
        config(),
        all(needs("b"), needs("vao")),
        only(&["A"], &server),
    )
    .await;
    assert!(
        reason(&ran).contains("needs itself to sign in"),
        "{}",
        reason(&ran)
    );
    let ran = run_with(
        config(),
        all(needs("vao"), Value::Null),
        only(&["Đăng nhập"], &server),
    )
    .await;
    assert!(
        reason(&ran).contains("cannot get its token from itself"),
        "{}",
        reason(&ran)
    );
    assert_eq!(server.trail(), "");
}

/// Two threads entering the login loop from both ends each hold the lock the other waits for.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn logins_in_a_circle_do_not_block_requests_side_by_side() {
    let server = Server::start();
    let needs = |id: &str| auth("loginRequest", &json!({ "request": id, "path": "$.t" }));
    let mut all = collection(&[
        with(get("A", "/a"), needs("l1")),
        with(get("B", "/b"), needs("l2")),
        with(get("L1", "/l1"), needs("l2")),
        with(get("L2", "/l2"), needs("l1")),
    ]);
    all["item"][2]["id"] = "l1".into();
    all["item"][3]["id"] = "l2".into();
    for _ in 0..200 {
        let run = RunOptions {
            parallel: Parallel {
                threads: 2,
                together: vec!["A".into(), "B".into()],
                ..Parallel::default()
            },
            ..only(&["A", "B"], &server)
        };
        let run = run_with(config(), all.clone(), run);
        let ran = tokio::time::timeout(Duration::from_secs(3), run).await;
        let ran = ran.expect("two threads wait on each other forever");
        for report in ran.reports() {
            let why = report.error().unwrap();
            assert!(why.contains("needs itself to sign in"), "{why}");
        }
    }
    assert_eq!(server.trail(), "");
}

/// A login request using `$response` can close a circle too, and it only shows while running.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn circles_through_a_response_do_not_block_requests_side_by_side() {
    let needs = |id: &str| auth("loginRequest", &json!({ "request": id, "path": "$.t" }));
    let uses = |item: Value, name: &str| {
        let value = format!("{{{{$response('{name}', '$.t', 'auto')}}}}");
        with_header(item, &value)
    };
    let mut two_logins = collection(&[
        with(get("A", "/a"), needs("l1")),
        with(get("B", "/b"), needs("l2")),
        uses(get("L1", "/l1"), "B"),
        uses(get("L2", "/l2"), "A"),
    ]);
    two_logins["item"][2]["id"] = "l1".into();
    two_logins["item"][3]["id"] = "l2".into();
    // B logs in through A, while A needs the response of B.
    let mut one_login = collection(&[uses(get("A", "/a"), "B"), with(get("B", "/b"), needs("a"))]);
    one_login["item"][0]["id"] = "a".into();
    for all in [two_logins, one_login] {
        let server = Server::start();
        for _ in 0..50 {
            let run = RunOptions {
                parallel: Parallel {
                    threads: 2,
                    together: vec!["A".into(), "B".into()],
                    ..Parallel::default()
                },
                ..only(&["A", "B"], &server)
            };
            let run = run_with(config(), all.clone(), run);
            let ran = tokio::time::timeout(Duration::from_secs(3), run).await;
            let ran = ran.expect("two threads wait on each other forever");
            for report in ran.reports() {
                let why = report.error().unwrap();
                assert!(
                    why.contains("the request waiting for it") || why.contains("needs itself"),
                    "{why}"
                );
            }
        }
        assert_eq!(server.trail(), "");
    }
}

#[tokio::test]
async fn a_long_chain_of_logins_stops_before_it_can_crash() {
    let needs = |id: &str| auth("loginRequest", &json!({ "request": id, "path": "$.t" }));
    let chain = |length: usize| -> Vec<Value> {
        (0..length)
            .map(|at| {
                let item = get(&format!("L{at}"), &format!("/{at}"));
                let next = format!("l{}", at + 1);
                let mut item = if at + 1 == length {
                    item
                } else {
                    with(item, needs(&next))
                };
                item["id"] = format!("l{at}").into();
                item
            })
            .collect()
    };
    for (length, is_sent) in [(10, true), (11, false), (200, false)] {
        let server = Server::start();
        for at in 0..length {
            server.reply(&format!("/{at}"), Reply::json(&json!({ "t": at })));
        }
        let run = run_with(config(), collection(&chain(length)), only(&["L0"], &server));
        let ran = run.await;
        assert_eq!(server.requests().len(), if is_sent { length } else { 0 });
        if !is_sent {
            let why = reason(&ran);
            assert!(
                why.contains("waiting on each other more than 10 levels"),
                "{why}"
            );
        }
    }
}

#[tokio::test]
async fn a_login_that_waits_for_the_request_it_serves_is_stopped() {
    let server = Server::start();
    let mut all = with_login(sign_in("$.t", json!({})), &[get("A", "/a")], json!([]));
    all["item"][1]["request"]["header"] =
        json!([{ "key": "X", "value": "{{$response('A', '$.x', 'auto')}}" }]);
    let ran = run_with(config(), all, only(&["A"], &server)).await;
    let why = reason(&ran);
    assert!(
        why.contains("A needs the response of the request waiting for it"),
        "{why}"
    );
    assert_eq!(server.trail(), "");
}

#[tokio::test]
async fn a_login_waits_for_its_question_to_be_answered() {
    let server = Server::start();
    server.reply("/vao", Reply::json(&json!({ "t": 1 })));
    let mut all = with_login(sign_in("$.t", json!({})), &[get("A", "/a")], json!([]));
    all["item"][1]["request"]["body"]["raw"] = "{{?Mã OTP}}".into();
    let mut options = only(&["A"], &server);
    let ran = run_with(config(), all.clone(), options.clone()).await;
    let why = reason(&ran);
    assert!(why.contains("unanswered: Mã OTP"), "{why}");
    assert_eq!(
        server.trail(),
        "",
        "many services lock the account after a few wrong codes"
    );
    options.answers = [("Mã OTP".to_owned(), "246810".to_owned())].into();
    run_with(config(), all, options).await;
    assert_eq!(server.trail(), "/vao /a");
    assert_eq!(server.requests()[0].text(), "246810");
}

#[tokio::test]
async fn a_script_can_send_with_a_config_too() {
    let server = Server::start();
    server.reply("/token", token("t1", 3600));
    let source = format!(
        "const answer = await pm.sendRequest({{ url: '{0}/a', auth: {{ type: 'oauth2', oauth2: [
            {{ key: 'grant_type', value: 'client_credentials' }}, {{ key: 'accessTokenUrl', value: '{0}/token' }},
            {{ key: 'clientId', value: 'a' }}] }} }});
         console.log(answer.code);",
        server.url("")
    );
    let ran = run(
        &server,
        collection(&[scripted("X", "/x", &[before(&source)])]),
    )
    .await;
    assert_eq!(ran.console(), ["200"]);
    assert_eq!(sent(&server, "/a"), ["Bearer t1"]);
}
