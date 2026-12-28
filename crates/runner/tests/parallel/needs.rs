//! Concurrent requests that need another request's response, or an answer from the user.

use std::time::Duration;

use s1post_core::Scope;
use s1post_runner::{Parallel, RunOptions, Selection};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::{
    support::{collection, config, get, options, run_with},
    threads,
};

fn with_header(mut item: Value, value: &str) -> Value {
    item["request"]["header"] = json!([{"key": "X-Token", "value": value}]);
    item
}

/// Path and `X-Token` header of every request received, in alphabetical order.
fn seen(server: &Server) -> Vec<String> {
    let requests = server.requests();
    let mut all: Vec<_> = requests
        .iter()
        .map(|request| {
            let token = request.header("X-Token").unwrap_or_default();
            format!("{} {token}", request.target()).trim().to_owned()
        })
        .collect();
    all.sort();
    all
}

fn numbered(count: usize) -> Vec<Scope> {
    let row = |at: usize| [("p", at.to_string())].into_iter().collect();
    (0..count).map(row).collect()
}

/// Some servers revoke the old token on issuing a new one, so threads signing in separately break each other.
#[tokio::test]
async fn laps_side_by_side_share_one_login() {
    for resend in ["'auto'", "'15m'"] {
        let server = Server::start();
        for token in ["t1", "t2", "t3", "t4"] {
            let reply = Reply::json(&json!({"token": token})).delay(Duration::from_millis(60));
            server.reply("/login", reply);
        }
        let token = format!("{{{{$response('Đăng nhập', '$.token', {resend})}}}}");
        let items = [
            get("Đăng nhập", "/login"),
            with_header(get("A", "/a"), &token),
        ];
        let run = RunOptions {
            selection: Selection::Only(vec!["A".into()]),
            iterations: Some(6),
            parallel: threads(3),
            ..options(&server)
        };
        run_with(config(), collection(&items), run).await;
        let mut expected = vec!["/a t1"; 6];
        expected.push("/login");
        assert_eq!(seen(&server), expected, "{resend}");
    }
}

/// Taking another iteration's order ID could keep the test green while checking the wrong thing.
#[tokio::test]
async fn a_lap_uses_its_own_response_before_any_other() {
    let server = Server::start();
    for lap in 0..4 {
        let created = Reply::json(&json!({"id": format!("đơn-{lap}")}));
        server.reply(&format!("/new/{lap}"), created);
    }
    server.reply("/rest", Reply::text("ok").delay(Duration::from_millis(60)));
    let items = [
        get("Tạo", "/new/{{p}}"),
        get("Nghỉ", "/rest"),
        with_header(
            get("Xem", "/see/{{p}}"),
            "{{$response('Tạo', '$.id', 'auto')}}",
        ),
    ];
    let run = RunOptions {
        data: numbered(4).into(),
        parallel: threads(4),
        ..options(&server)
    };
    run_with(config(), collection(&items), run).await;
    let requests = server.requests();
    let mut checked = 0;
    for request in requests
        .iter()
        .filter(|one| one.target().starts_with("/see"))
    {
        let lap = request.target().trim_start_matches("/see/");
        let token = request.header("X-Token").unwrap();
        assert!(token.ends_with(&format!("-{lap}")), "{lap}: {token}");
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[tokio::test]
async fn a_group_reads_earlier_responses_and_leaves_its_own_behind() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({"token": "t1"})));
    server.reply("/b", Reply::json(&json!({"id": 7})));
    let token = "{{$response('Đăng nhập', '$.token')}}";
    let items = [
        get("Đăng nhập", "/login"),
        with_header(get("A", "/a"), token),
        with_header(get("B", "/b"), token),
        with_header(get("C", "/c"), "{{$response('B', '$.id')}}"),
    ];
    let run = RunOptions {
        parallel: Parallel {
            together: vec!["A".into(), "B".into()],
            ..threads(2)
        },
        ..options(&server)
    };
    run_with(config(), collection(&items), run).await;
    assert_eq!(seen(&server), ["/a t1", "/b t1", "/c 7", "/login"]);
}

#[tokio::test]
async fn an_answer_reaches_every_lap() {
    let server = Server::start();
    let run = RunOptions {
        iterations: Some(3),
        parallel: threads(3),
        answers: [("Mã OTP".to_owned(), "123456".to_owned())].into(),
        ..options(&server)
    };
    let items = [with_header(get("A", "/a"), "{{?Mã OTP}}")];
    run_with(config(), collection(&items), run).await;
    assert_eq!(seen(&server), ["/a 123456"; 3]);
}

/// Two requests needing each other must stop with a reason, even when two threads start at both ends.
#[tokio::test]
async fn laps_that_need_each_other_do_not_wait_forever() {
    let server = Server::start();
    let items = [
        with_header(get("A", "/a"), "{{$response('B', '$.id', 'auto')}}"),
        with_header(get("B", "/b"), "{{$response('A', '$.id', 'auto')}}"),
    ];
    let run = RunOptions {
        parallel: Parallel {
            together: vec!["A".into(), "B".into()],
            ..threads(2)
        },
        ..options(&server)
    };
    let run = run_with(config(), collection(&items), run);
    let ran = tokio::time::timeout(Duration::from_secs(5), run).await;
    let ran = ran.expect("two requests wait on each other forever");
    let reports = ran.reports();
    let failed = reports.iter().filter(|report| report.failed()).count();
    assert_eq!(failed, 2);
    assert!(server.requests().is_empty());
}
