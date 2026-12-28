//! Concurrent iterations, concurrent requests within one, rerunning some places and rerunning test scripts.

#[path = "../support/mod.rs"]
mod support;

mod needs;

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use s1post_core::{Headers, Scope};
use s1post_model::{Collection, Encoding, UrlDef};
use s1post_runner::{
    Event, Lane, Listener, Ordered, Parallel, Pick, Replay, RunEnd, RunOptions, Runner, Selection,
};
use s1post_script::ResponseView;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{after, before, collection, config, get, options, run_with, scripted, text};

fn rows(count: u32) -> Vec<Scope> {
    (0..count)
        .map(|at| [("p", format!("dòng {at}"))].into_iter().collect())
        .collect()
}

fn threads(count: u32) -> Parallel {
    Parallel {
        threads: count,
        ..Parallel::default()
    }
}

/// Counts a variable up, compares with this iteration's number, and takes the iteration's own cookie.
fn steps() -> Vec<Value> {
    let count = "pm.environment.set('đếm', (pm.environment.get('đếm') || 0) + 1);
        global_seen = (typeof global_seen === 'undefined' ? 0 : global_seen) + 1;";
    let check = "pm.test('riêng', () => {
            pm.expect(pm.environment.get('đếm')).to.eql(1);
            pm.expect(global_seen).to.eql(1);
        });
        pm.environment.set('cuối', pm.iterationData.get('p'));
        console.log(pm.info.iteration, pm.iterationData.get('p'));";
    vec![
        scripted("A", "/a?p={{p}}", &[before(count)]),
        scripted("B", "/b?p={{p}}", &[after(check)]),
    ]
}

/// Keeps events with where they came from.
#[derive(Default)]
struct Heard(Mutex<Vec<(Lane, Event)>>);

impl Listener for Heard {
    fn on(&self, _: &Event) {}

    fn on_lane(&self, lane: Lane, event: &Event) {
        self.0.lock().unwrap().push((lane, event.clone()));
    }
}

/// Only understands sequential events.
#[derive(Default)]
struct Plain(Mutex<Vec<String>>);

impl Listener for Plain {
    fn on(&self, event: &Event) {
        let line = match event {
            Event::IterationStarted { iteration } => format!("[{iteration}"),
            Event::IterationFinished { iteration } => format!("{iteration}]"),
            Event::Console { values, .. } => format!("in {}", values[0]),
            Event::ItemFinished(report) => report.item.name.clone(),
            _ => return,
        };
        self.0.lock().unwrap().push(line);
    }
}

async fn go(
    items: &[Value],
    options: RunOptions,
    listener: Arc<dyn Listener>,
) -> s1post_runner::RunOutcome {
    let collection = Collection::from_value(&collection(items)).unwrap();
    let runner = Runner::new(config()).unwrap();
    runner.run(&collection, options, listener).await.unwrap()
}

/// The script leaves a function in its environment that holds everything of the run.
#[tokio::test]
async fn a_run_holds_nothing_after_it_ends() {
    let server = Server::start();
    server.reply("/slow", Reply::text("ok").delay(Duration::from_secs(30)));
    let keep = after("later = () => pm.test('sau', () => {});");
    let quick = [scripted("A", "/a", std::slice::from_ref(&keep))];
    let slow = [quick[0].clone(), get("B", "/slow")];
    let together = Parallel {
        together: vec!["A".into(), "B".into()],
        ..threads(4)
    };
    for (items, parallel) in [
        (&quick[..], threads(1)),
        (&quick[..], threads(4)),
        (&slow[..], threads(1)),
        (&slow[..], threads(4)),
        (&slow[..], together),
    ] {
        let listener = Arc::new(Plain::default());
        let left = Arc::downgrade(&listener);
        let run = RunOptions {
            iterations: Some(4),
            parallel,
            ..options(&server)
        };
        let run = go(items, run, listener);
        let _ = tokio::time::timeout(Duration::from_millis(300), run).await;
        let waited = Instant::now();
        while left.strong_count() > 0 {
            assert!(waited.elapsed() < Duration::from_secs(3), "still held");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

#[tokio::test]
async fn laps_side_by_side_do_not_see_each_other() {
    let server = Server::start();
    server.reply("/a", Reply::text("ok").delay(Duration::from_millis(60)));
    let heard = Arc::new(Heard::default());
    let started = Instant::now();
    let run = RunOptions {
        data: rows(8).into(),
        parallel: threads(4),
        ..options(&server)
    };
    let outcome = go(&steps(), run, heard.clone()).await;
    // Run one after another, the eight waits alone would take 480 ms.
    assert!(
        started.elapsed() < Duration::from_millis(400),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(outcome.end, RunEnd::Completed);
    let last = outcome.scopes.environment.get("cuối").unwrap();
    assert_eq!(last, "dòng 7");
    let heard = heard.0.lock().unwrap();
    let mut checked = 0;
    for (lane, event) in heard.iter() {
        match event {
            Event::ItemFinished(report) => {
                assert_eq!(report.iteration, lane.iteration);
                assert_eq!(report.failed_tests().count(), 0, "{:?}", report.tests);
                let url = report.exchange().unwrap().last().request.url.to_string();
                assert!(
                    url.ends_with(&format!("d%C3%B2ng%20{}", lane.iteration)),
                    "{url}"
                );
                checked += 1;
            }
            Event::Console { values, .. } => assert_eq!(values[0], json!(lane.iteration)),
            _ => {}
        }
    }
    assert_eq!(checked, 16);
}

#[tokio::test]
async fn an_old_listener_still_hears_laps_in_order() {
    let server = Server::start();
    // The first iteration is the slowest.
    server.reply("/a", Reply::text("ok").delay(Duration::from_millis(120)));
    server.reply("/a", Reply::text("ok"));
    let plain = Arc::new(Plain::default());
    let ordered = Arc::new(Ordered::new(plain.clone(), 0..3));
    let run = RunOptions {
        data: rows(3).into(),
        parallel: threads(3),
        ..options(&server)
    };
    go(&steps(), run, ordered.clone()).await;
    ordered.finish();
    let heard = plain.0.lock().unwrap().join(" ");
    assert_eq!(heard, "[0 A in 0 B 0] [1 A in 1 B 1] [2 A in 2 B 2]");
}

#[tokio::test]
async fn cookies_stay_in_their_own_thread_unless_shared() {
    for (shared, kept) in [(false, false), (true, true)] {
        let server = Server::start();
        server.reply("/a", Reply::text("ok").header("Set-Cookie", "phien=1"));
        let config = config();
        let jar = config.jar.clone();
        let run = RunOptions {
            iterations: Some(2),
            parallel: Parallel {
                shared_cookies: shared,
                ..threads(2)
            },
            ..options(&server)
        };
        run_with(config, collection(&[get("A", "/a")]), run).await;
        assert_eq!(!jar.all().is_empty(), kept, "{shared}");
    }
}

#[tokio::test]
async fn one_broken_lap_stops_the_others() {
    let server = Server::start();
    let broken = scripted(
        "A",
        "/a",
        &[after(
            "pm.test('x', () => pm.expect(pm.info.iteration).to.not.eql(1));",
        )],
    );
    let run = RunOptions {
        iterations: Some(500),
        parallel: threads(3),
        stop_on_failure: true,
        ..options(&server)
    };
    let ran = run_with(config(), collection(&[broken]), run).await;
    assert_eq!(ran.outcome.end, RunEnd::StoppedOnFailure);
    assert!(ran.reports().len() < 100, "{}", ran.reports().len());
}

#[tokio::test]
async fn billions_of_laps_cost_nothing_until_they_run() {
    let server = Server::start();
    let broken = scripted(
        "A",
        "/a",
        &[after("pm.test('x', () => pm.expect(1).to.eql(2));")],
    );
    for count in [1, 3] {
        let run = RunOptions {
            iterations: Some(u32::MAX),
            parallel: threads(count),
            stop_on_failure: true,
            ..options(&server)
        };
        let ordered = Arc::new(Ordered::new(Arc::new(Plain::default()), 0..u32::MAX));
        let outcome = go(std::slice::from_ref(&broken), run, ordered).await;
        assert_eq!(outcome.end, RunEnd::StoppedOnFailure);
    }
}

#[tokio::test]
async fn chosen_neighbours_run_together_and_their_changes_are_merged() {
    let server = Server::start();
    for path in ["/1", "/2", "/3"] {
        server.reply(path, Reply::text("ok").delay(Duration::from_millis(100)));
    }
    let set = |name: &str| {
        let path = format!("/{name}");
        let source = format!(
            "pm.environment.set('k{name}', 'v{name}'); pm.environment.set('chung', '{name}');
             pm.environment.unset('bỏ{name}');"
        );
        scripted(name, &path, &[after(&source)])
    };
    let items = [
        set("1"),
        set("2"),
        set("3"),
        get("sau", "/{{k1}}{{k2}}{{k3}}{{chung}}{{bỏ2}}"),
    ];
    let mut run = RunOptions {
        parallel: Parallel {
            together: vec!["1".into(), "2".into(), "3".into(), "không có".into()],
            ..threads(3)
        },
        ..options(&server)
    };
    run.environment.set("bỏ2", "x");
    let started = Instant::now();
    let ran = run_with(config(), collection(&items), run).await;
    assert!(
        started.elapsed() < Duration::from_millis(250),
        "{:?}",
        started.elapsed()
    );
    assert!(
        server.trail().ends_with(" /v1v2v33%7B%7Bb%E1%BB%8F2%7D%7D"),
        "{}",
        server.trail()
    );
    assert_eq!(text(&ran, "environment", "k2"), "v2");
}

#[tokio::test]
async fn threads_limit_what_is_sent_at_once() {
    let server = Server::start();
    let items: Vec<Value> = (0..6)
        .map(|at| get(&at.to_string(), &format!("/{at}")))
        .collect();
    for at in 0..6 {
        server.reply(
            &format!("/{at}"),
            Reply::text("ok").delay(Duration::from_millis(50)),
        );
    }
    let run = RunOptions {
        parallel: Parallel {
            together: (0..6).map(|at| at.to_string()).collect(),
            ..threads(2)
        },
        ..options(&server)
    };
    let started = Instant::now();
    run_with(config(), collection(&items), run).await;
    assert!(
        started.elapsed() >= Duration::from_millis(150),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn picks_run_only_those_places_with_their_own_row() {
    let server = Server::start();
    let run = RunOptions {
        data: rows(3).into(),
        picks: vec![Pick {
            iteration: 2,
            items: vec!["B".into()],
        }],
        ..options(&server)
    };
    let items = [get("A", "/a"), get("B", "/b?p={{p}}"), get("C", "/c")];
    let ran = run_with(config(), collection(&items), run).await;
    assert_eq!(server.trail(), "/b?p=d%C3%B2ng%202");
    assert_eq!(ran.reports()[0].iteration, 2);
}

#[tokio::test]
async fn tests_run_again_on_the_kept_answer_without_sending() {
    let server = Server::start();
    let source = "pm.test('mã', () => pm.response.to.have.status(201));
        pm.test('body', () => pm.expect(pm.response.json().tên).to.eql('Nguyễn 🎉'));
        pm.test('header', () => pm.expect(pm.request.headers.get('X-Da-Gui')).to.eql('có'));
        pm.environment.set('mới', pm.request.url.toString());
        pm.sendRequest(pm.environment.get('base') + '/phụ', () => {});";
    let items = [
        get("Khác", "/khác"),
        scripted(
            "A",
            "/a",
            &[before("throw new Error('không được chạy')"), after(source)],
        ),
    ];
    let collection = Collection::from_value(&collection(&items)).unwrap();
    let runner = Runner::new(config()).unwrap();
    let replay = Replay {
        url: UrlDef::parse("http://cu.vn/a?x=1")
            .to_wire(Encoding::Standard)
            .unwrap(),
        headers: Headers::from_iter([("X-Da-Gui", "có")]),
        response: ResponseView {
            status: 201,
            body: json!({"tên": "Nguyễn 🎉"}).to_string().into(),
            reason: String::new(),
            headers: Headers::new(),
            time_ms: 5,
            size: 0,
        },
    };
    let run = RunOptions {
        selection: Selection::Only(vec!["A".into()]),
        ..options(&server)
    };
    let done = runner
        .test_again(&collection, run, replay, Arc::new(Heard::default()))
        .await
        .unwrap();
    let failed = |test: &&s1post_runner::TestReport| {
        matches!(test.result.status, s1post_script::TestStatus::Failed(_))
    };
    assert_eq!(done.tests.len(), 3);
    assert_eq!(
        done.tests.iter().filter(failed).count(),
        0,
        "{:?}",
        done.tests
    );
    assert!(done.script_errors.is_empty(), "{:?}", done.script_errors);
    assert_eq!(done.script_requests, 1);
    assert_eq!(server.trail(), "/ph%E1%BB%A5");
    assert_eq!(
        done.scopes.environment.get("mới").unwrap(),
        "http://cu.vn/a?x=1"
    );
}
