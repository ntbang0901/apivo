//! Iterations, request jumps, stopping on failure, retries, time limits and choosing what to run.

mod support;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use s1post_core::Scope;
use s1post_model::Collection;
use s1post_runner::{
    Beyond, DataRows, Event, ItemOutcome, Limits, Listener, PlanError, Retry, Rows, RunEnd,
    RunOptions, Runner, Selection,
};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{
    Ran, after, before, collection, config, get, options, run, run_with, scripted, text,
};

const fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn rows(paths: &[&str]) -> Vec<Scope> {
    paths
        .iter()
        .map(|path| [("p", *path)].into_iter().collect())
        .collect()
}

async fn go(server: &Server, items: &[Value], change: impl FnOnce(&mut RunOptions)) -> Ran {
    let mut options = options(server);
    change(&mut options);
    run_with(config(), collection(items), options).await
}

#[tokio::test]
async fn each_row_is_one_iteration_and_the_last_row_repeats() {
    let cases: [(&[&str], Option<u32>, &str); 5] = [
        (&[], None, "/%7B%7Bp%7D%7D"),
        (&["1", "2"], None, "/1 /2"),
        (&["1", "2"], Some(4), "/1 /2 /2 /2"),
        (&["1", "2"], Some(1), "/1"),
        (&[], Some(2), "/%7B%7Bp%7D%7D /%7B%7Bp%7D%7D"),
    ];
    for (paths, iterations, trail) in cases {
        let server = Server::start();
        let ran = go(&server, &[get("A", "/{{p}}")], |options| {
            options.data = rows(paths).into();
            options.iterations = iterations;
        })
        .await;
        assert_eq!(server.trail(), trail);
        assert_eq!(ran.outcome.end, RunEnd::Completed);
    }
}

#[tokio::test]
async fn extra_iterations_repeat_the_last_row_start_over_or_do_not_run() {
    let cases = [
        (Beyond::Last, "/1 /2 /3 /3 /3"),
        (Beyond::Loop, "/1 /2 /3 /1 /2"),
        (Beyond::Stop, "/1 /2 /3"),
    ];
    for (beyond, trail) in cases {
        let server = Server::start();
        let ran = go(&server, &[get("A", "/{{p}}")], |options| {
            options.data = rows(&["1", "2", "3"]).into();
            options.beyond = beyond;
            options.iterations = Some(5);
        })
        .await;
        assert_eq!(server.trail(), trail);
        assert_eq!(ran.outcome.broken, None);
    }
}

/// The first two rows can be read, the next cannot.
#[derive(Debug)]
struct Torn;

impl DataRows for Torn {
    fn len(&self) -> u32 {
        4
    }

    fn row(&self, at: u32) -> Result<Scope, String> {
        match at {
            0 | 1 => Ok(rows(&["1", "2"])[at as usize].clone()),
            _ => Err("could not read row 3".into()),
        }
    }
}

#[tokio::test]
async fn a_row_that_cannot_be_read_ends_the_run_with_the_reason() {
    let server = Server::start();
    let ran = go(&server, &[get("A", "/{{p}}")], |options| {
        options.data = Rows::Read(Arc::new(Torn));
    })
    .await;
    assert_eq!(server.trail(), "/1 /2");
    assert_eq!(ran.outcome.broken.as_deref(), Some("could not read row 3"));
}

#[tokio::test]
async fn variables_live_on_into_the_next_iteration() {
    let server = Server::start();
    let source = "pm.variables.set('cục bộ', (pm.variables.get('cục bộ') || 0) + 1);
        pm.environment.set('env', (pm.environment.get('env') || 0) + 1);
        console.log(pm.info.iteration, pm.info.iterationCount, pm.iterationData.get('p'));";
    let item = scripted("A", "/{{cục bộ}}/{{env}}", &[before(source)]);
    let ran = go(&server, &[item], |options| {
        options.data = rows(&["x", "y"]).into()
    })
    .await;
    assert_eq!(server.trail(), "/1/1 /2/2");
    assert_eq!(ran.console(), ["0 2 x", "1 2 y"]);
    assert_eq!(text(&ran, "environment", "env"), "2");
}

#[tokio::test]
async fn next_request_can_end_the_iteration_or_go_back() {
    let server = Server::start();
    let stop = scripted("A", "/a", &[after("pm.execution.setNextRequest(null);")]);
    let ran = go(&server, &[stop, get("B", "/b")], |options| {
        options.iterations = Some(2)
    })
    .await;
    assert_eq!(ran.names(), ["A", "A"]);
    assert_eq!(ran.outcome.end, RunEnd::Completed);

    let lost = scripted(
        "A",
        "/a",
        &[after("pm.execution.setNextRequest('không có');")],
    );
    let ran = go(&server, &[lost, get("B", "/b")], |options| {
        options.iterations = Some(2)
    })
    .await;
    assert_eq!(ran.names(), ["A", "A"]);
    assert!(
        ran.warnings()[0].contains("\"không có\""),
        "{:?}",
        ran.warnings()
    );

    let source = "const n = (pm.variables.get('n') || 0) + 1; pm.variables.set('n', n);
        if (n < 3) pm.execution.setNextRequest('A');";
    let items = [
        get("A", "/a"),
        scripted("B", "/b", &[after(source)]),
        get("C", "/c"),
    ];
    let ran = run(&server, collection(&items)).await;
    assert_eq!(ran.names(), ["A", "B", "A", "B", "A", "B", "C"]);
}

#[tokio::test]
async fn next_request_means_the_last_request_with_that_name() {
    let server = Server::start();
    let items = [
        scripted("A", "/a", &[after("pm.execution.setNextRequest('X');")]),
        get("X", "/x1"),
        get("B", "/b"),
        get("X", "/x2"),
    ];
    let ran = go(&server, &items, |options| options.iterations = Some(2)).await;
    assert_eq!(server.trail(), "/a /x2 /a /x2");
    // Said once, although every iteration jumps.
    assert_eq!(
        ran.warnings(),
        [
            "2 requests are named \"X\", and setNextRequest picks the last one. Use the ID to pick another"
        ]
    );
}

#[tokio::test]
async fn a_later_script_changes_the_next_request_only_if_it_says_so() {
    let choose = |name: &str| format!("pm.execution.setNextRequest('{name}');");
    for (last, trail) in [("1;".to_owned(), "/a /c"), (choose("D"), "/a /d")] {
        let server = Server::start();
        let items = [
            scripted("A", "/a", &[before(&choose("C")), after(&last)]),
            get("B", "/b"),
            scripted("C", "/c", &[after("pm.execution.setNextRequest(null);")]),
            get("D", "/d"),
        ];
        run(&server, collection(&items)).await;
        assert_eq!(server.trail(), trail);
    }
}

#[tokio::test]
async fn stopping_on_failure_ends_the_whole_run() {
    let broken = [
        scripted(
            "Hỏng",
            "/x",
            &[after("pm.test('t', () => { throw new Error('x'); });")],
        ),
        scripted("Hỏng", "/x", &[after("không_có();")]),
        support::item(
            "Hỏng",
            json!({"method": "GET", "url": "http://127.0.0.1:1/"}),
            json!([]),
        ),
        support::item("Hỏng", json!({"method": "GET", "url": ""}), json!([])),
    ];
    for broken in broken {
        let server = Server::start();
        let items = [get("A", "/a"), broken.clone(), get("C", "/c")];
        let ran = go(&server, &items, |options| {
            options.iterations = Some(2);
            options.stop_on_failure = true;
        })
        .await;
        assert_eq!(ran.names(), ["A", "Hỏng"], "{broken}");
        assert_eq!(ran.outcome.end, RunEnd::StoppedOnFailure);

        let ran = run(&server, collection(&items)).await;
        assert_eq!(ran.names(), ["A", "Hỏng", "C"], "{broken}");
        assert_eq!(ran.outcome.end, RunEnd::Completed);
    }
}

#[tokio::test]
async fn a_broken_first_script_stops_before_anything_is_sent() {
    let broken = "pm.test('t', () => { throw new Error('x'); }); console.log('chạy hết');";
    let events = [
        before(broken),
        before("console.log('script sau');"),
        after("console.log('test');"),
    ];
    let items = [scripted("A", "/a", &events), get("B", "/b")];
    let server = Server::start();
    let ran = go(&server, &items, |options| options.stop_on_failure = true).await;
    assert_eq!(server.trail(), "");
    assert_eq!(ran.console(), ["chạy hết"]);
    assert_eq!(ran.outcome.end, RunEnd::StoppedOnFailure);
    let reports = ran.reports();
    assert!(matches!(reports[0].outcome, ItemOutcome::Skipped));
    let note = "the pre-request script failed, so the request was not sent";
    assert_eq!(reports[0].warnings, [note]);
    assert_eq!(ran.warnings(), [note]);
}

/// Reports of the CLI and every other UI read only `ItemReport`.
#[tokio::test]
async fn every_warning_of_a_request_is_in_its_report() {
    let server = Server::with_replies(&json!({
        "/a": {"headers": [["Set-Cookie", "a=1; Domain=khac.example"]]},
        "/zip": {"headers": [["Content-Encoding", "gzip"]], "body": "không phải gzip"},
    }));
    let next = |name: &str| format!("pm.execution.setNextRequest('{name}');");
    let nested = "await pm.execution.runRequest('Con');";
    let mut unsigned = get("Con", "/zip");
    unsigned["request"]["header"] = json!([{"key": "H", "value": "{{chưa có}}"}]);
    unsigned["request"]["auth"] = json!({"type": "lạ", "lạ": []});
    let items = [
        scripted("A", "/a", &[after(&next("B"))]),
        scripted("B", "/b", &[before(nested), after(&next("không có"))]),
        unsigned,
    ];
    let ran = go(&server, &items, |options| options.iterations = Some(2)).await;
    let reported: Vec<_> = ran
        .reports()
        .iter()
        .flat_map(|report| report.warnings.clone())
        .collect();
    assert_eq!(reported, ran.warnings());
    for part in ["cookie \"a\"", "gzip", "chưa có", "lạ auth", "\"không có\""] {
        let count = reported.iter().filter(|text| text.contains(part)).count();
        assert!(count >= 1, "{part}: {reported:?}");
    }
}

#[tokio::test]
async fn stopping_on_errors_only_goes_past_a_failed_test() {
    let server = Server::start();
    let test = after("pm.test('t', () => { throw new Error('x'); });");
    let items = [
        scripted("A", "/a", &[test]),
        scripted("B", "/b", &[after("không_có();")]),
        get("C", "/c"),
    ];
    let ran = go(&server, &items, |options| options.stop_on_error = true).await;
    assert_eq!(ran.names(), ["A", "B"]);
    assert_eq!(ran.outcome.end, RunEnd::StoppedOnFailure);
}

#[tokio::test]
async fn stopping_on_errors_only_sends_nothing_after_a_broken_first_script() {
    let server = Server::start();
    let items = [scripted("A", "/a", &[before("không_có();"), after("")])];
    let ran = go(&server, &items, |options| options.stop_on_error = true).await;
    assert_eq!(server.trail(), "");
    assert_eq!(ran.outcome.end, RunEnd::StoppedOnFailure);
}

#[tokio::test]
async fn an_error_status_is_not_a_failure_by_itself() {
    let server = Server::with_replies(&json!({"/a": {"status": 500}}));
    let ran = go(&server, &[get("A", "/a"), get("B", "/b")], |options| {
        options.stop_on_failure = true;
    })
    .await;
    assert_eq!(ran.names(), ["A", "B"]);
    assert!(!ran.reports()[0].failed());
}

#[tokio::test]
async fn the_delay_comes_between_requests_only() {
    let server = Server::start();
    let clock = Instant::now();
    let ran = go(&server, &[get("A", "/a"), get("B", "/b")], |options| {
        options.delay = ms(150);
        options.iterations = Some(2);
    })
    .await;
    assert!(clock.elapsed() >= ms(450), "{:?}", clock.elapsed());
    let started: Vec<_> = ran
        .reports()
        .iter()
        .map(|report| report.started_at)
        .collect();
    for pair in started.windows(2) {
        assert!(pair[1].duration_since(pair[0]).unwrap() >= ms(150));
    }
    // Only three delays for four requests.
    assert!(ran.outcome.elapsed < ms(600), "{:?}", ran.outcome.elapsed);
}

fn retry(times: u32, on_error_status: bool) -> Option<Retry> {
    Some(Retry {
        times,
        wait: ms(1),
        on_error_status,
    })
}

fn attempts(ran: &Ran) -> Vec<(u32, bool)> {
    let attempt = |event: &Event| match event {
        Event::ItemRetried(report) => Some((report.attempt, false)),
        Event::ItemFinished(report) => Some((report.attempt, true)),
        _ => None,
    };
    ran.events.iter().filter_map(attempt).collect()
}

#[tokio::test]
async fn a_failed_request_is_run_again_until_it_passes() {
    let table = json!({"/a": [{"status": 503}, {"status": 503}, {"status": 200}]});
    let source = "pm.environment.set('n', (pm.environment.get('n') || 0) + 1);
        pm.test('xong', () => pm.response.to.have.status(200));";
    let item = scripted("A", "/a", &[after(source)]);

    let server = Server::with_replies(&table);
    let ran = go(&server, std::slice::from_ref(&item), |options| {
        options.retry = retry(5, false)
    })
    .await;
    assert_eq!(attempts(&ran), [(1, false), (2, false), (3, true)]);
    assert_eq!(ran.tests(), ["+xong"]);
    assert_eq!(text(&ran, "environment", "n"), "3");

    let server = Server::with_replies(&table);
    let ran = go(&server, &[item], |options| options.retry = retry(1, false)).await;
    assert_eq!(attempts(&ran), [(1, false), (2, true)]);
    assert_eq!(ran.tests(), ["-xong"]);
}

#[tokio::test]
async fn retrying_on_the_status_alone_must_be_asked_for() {
    let table = json!({"/a": [{"status": 503}, {"status": 200}]});
    for (on_error_status, expected) in [
        (false, vec![(1, true)]),
        (true, vec![(1, false), (2, true)]),
    ] {
        let server = Server::with_replies(&table);
        let ran = go(&server, &[get("A", "/a")], |options| {
            options.retry = retry(3, on_error_status);
        })
        .await;
        assert_eq!(attempts(&ran), expected);
    }
}

#[tokio::test]
async fn the_total_limit_stops_everything() {
    let server = Server::start();
    server.reply("/slow", Reply::text("x").delay(ms(5000)));
    let items = [get("A", "/a"), get("Chậm", "/slow"), get("C", "/c")];
    let ran = go(&server, &items, |options| {
        options.limits.total = Some(ms(400));
    })
    .await;
    assert_eq!(ran.outcome.end, RunEnd::TimedOut);
    assert_eq!(ran.names(), ["A"]);
    assert!(ran.outcome.elapsed < ms(2000), "{:?}", ran.outcome.elapsed);
}

#[tokio::test]
async fn a_slow_request_or_script_fails_alone() {
    let server = Server::start();
    server.reply("/slow", Reply::text("x").delay(ms(5000)));
    let items = [
        get("Chậm", "/slow"),
        scripted("Lặp mãi", "/b", &[before("for (;;);")]),
        get("C", "/c"),
    ];
    let ran = go(&server, &items, |options| {
        options.limits = Limits {
            total: None,
            request: Some(ms(200)),
            script: Some(ms(200)),
        };
    })
    .await;
    assert_eq!(ran.names(), ["Chậm", "Lặp mãi", "C"]);
    let reports = ran.reports();
    let error = reports[0].error().unwrap();
    assert!(error.contains("200"), "{error}");
    assert!(
        ran.script_errors()[0].contains("Lặp mãi"),
        "{:?}",
        ran.script_errors()
    );
    assert!(matches!(reports[1].outcome, ItemOutcome::Answered(_)));
    assert!(!reports[2].failed());
    assert!(ran.outcome.elapsed < ms(3000), "{:?}", ran.outcome.elapsed);
}

struct Silent;

impl Listener for Silent {
    fn on(&self, _: &Event) {}
}

#[tokio::test]
async fn dropping_the_run_stops_it() {
    let server = Server::start();
    let endless = scripted("A", "/a", &[after("pm.execution.setNextRequest('A');")]);
    let collection = Collection::from_value(&collection(&[endless])).unwrap();
    let runner = Runner::new(config()).unwrap();
    let run = runner.run(&collection, options(&server), Arc::new(Silent));
    assert!(tokio::time::timeout(ms(300), run).await.is_err());
    // A request in flight may still arrive.
    tokio::time::sleep(ms(100)).await;
    let count = server.requests().len();
    assert!(count > 1);
    tokio::time::sleep(ms(200)).await;
    assert_eq!(server.requests().len(), count);
}

#[tokio::test]
async fn selection_keeps_the_collection_order_unless_told_otherwise() {
    let folder = |name: &str, items: &[Value]| json!({"name": name, "item": items});
    let tree = [
        folder("F", &[get("A", "/a"), get("B", "/b")]),
        folder("G", &[get("C", "/c")]),
        get("D", "/d"),
    ];
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    let cases = [
        (Selection::All, "/a /b /c /d"),
        (Selection::Only(names(&["D", "F"])), "/a /b /d"),
        (Selection::InOrder(names(&["D", "F", "D"])), "/d /a /b /d"),
        (Selection::Only(names(&["F/B"])), "/b"),
    ];
    for (selection, trail) in cases {
        let server = Server::start();
        go(&server, &tree, |options| {
            options.selection = selection.clone()
        })
        .await;
        assert_eq!(server.trail(), trail, "{selection:?}");
    }

    let server = Server::start();
    let collection = Collection::from_value(&collection(&tree)).unwrap();
    let options = RunOptions {
        selection: Selection::Only(names(&["A", "gõ sai"])),
        ..options(&server)
    };
    let result = Runner::new(config())
        .unwrap()
        .run(&collection, options, Arc::new(Silent))
        .await;
    assert_eq!(result.unwrap_err(), PlanError::NotFound("gõ sai".into()));
    assert_eq!(server.trail(), "");
}

#[tokio::test]
async fn a_request_outside_the_selection_is_not_a_next_request() {
    let server = Server::start();
    let items = [
        scripted("A", "/a", &[after("pm.execution.setNextRequest('B');")]),
        get("B", "/b"),
        get("C", "/c"),
    ];
    let ran = go(&server, &items, |options| {
        options.selection = Selection::Only(vec!["A".into(), "C".into()]);
    })
    .await;
    assert_eq!(server.trail(), "/a");
    assert_eq!(ran.warnings().len(), 1);
}
