//! A script must never hang or crash the program.

mod support;

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use async_trait::async_trait;
use bytes::Bytes;
use s1post_script::{
    CookieCall, CookieView, Engine, EngineConfig, Host, HostError, LogLevel, Outcome, Phase,
    RunCall, RunReply, Script, SendReply, TestStatus, VaultCall,
};
use serde_json::{Value, json};
use support::{BASE, FakeHost, engine, error_of, response, run, run_with, script};
use tokio::sync::oneshot;

fn short(source: &str) -> Script {
    let mut script = script(source);
    script.timeout = Some(Duration::from_millis(300));
    script
}

fn unlimited(source: &str) -> Script {
    let mut script = script(source);
    script.timeout = None;
    script
}

fn assert_timed_out(outcome: &Outcome) {
    let error = outcome
        .error
        .as_ref()
        .expect("there must be a timeout error");
    assert_eq!(error.name, "TimeoutError", "{error}");
    assert!(error.message.contains("Đăng nhập"), "{error}");
    assert!(
        outcome.elapsed < Duration::from_secs(5),
        "{:?}",
        outcome.elapsed
    );
}

#[tokio::test]
async fn infinite_loop_stops_at_the_timeout() {
    let (outcome, host) = run_with(
        short(
            "pm.test('a', () => {}); pm.environment.set('k', 1); console.log('x');
             try { for (;;); } catch (e) { console.log('catch'); } finally { console.log('finally'); }",
        ),
        FakeHost::default(),
    )
    .await;
    assert_timed_out(&outcome);
    assert!(outcome.elapsed >= Duration::from_millis(300));
    assert_eq!(outcome.tests.len(), 1);
    assert_eq!(outcome.scopes.environment.get("k"), Some(&json!(1)));
    assert_eq!(host.printed(), "x");
}

#[tokio::test]
async fn large_result_survives_the_timeout() {
    let source = "for (let i = 0; i < 2000; i += 1) pm.globals.set('k' + i, { i }); for (;;);";
    let mut script = script(source);
    // Long enough for a busy machine to still set 2000 variables in time.
    script.timeout = Some(Duration::from_secs(2));
    let (outcome, _) = run_with(script, FakeHost::default()).await;
    assert_timed_out(&outcome);
    assert_eq!(outcome.scopes.globals.values.len(), 2000);
}

#[tokio::test]
async fn infinite_loops_outside_the_main_body_stop_too() {
    for source in [
        "setTimeout(() => { for (;;); }, 1);",
        "Promise.resolve().then(() => { for (;;); });",
        // Does not return a Promise, because a chain of waiting Promises would run out of memory before the time runs out.
        "const again = () => { Promise.resolve().then(again); }; again();",
        "await null; for (;;);",
        "pm.test('a', () => { for (;;); });",
        "/^(a+)+$/.test('a'.repeat(40) + 'b');",
    ] {
        let (outcome, _) = run_with(short(source), FakeHost::default()).await;
        assert_timed_out(&outcome);
    }
}

#[tokio::test]
async fn reading_the_result_cannot_hang() {
    let source = "pm.environment.set('bad', { toJSON() { for (;;); } }); pm.test('a', () => {});";
    let (outcome, _) = run_with(short(source), FakeHost::default()).await;
    assert!(outcome.error.is_some());
    assert_eq!(outcome.tests.len(), 1);
    assert!(outcome.elapsed < Duration::from_secs(5));
}

#[tokio::test]
async fn forgotten_interval_stops_at_the_timeout() {
    let (outcome, _) = run_with(
        short("setInterval(() => {}, 5); pm.test('a', () => {});"),
        FakeHost::default(),
    )
    .await;
    assert_timed_out(&outcome);
    assert!(
        error_of(&outcome).contains("clearInterval"),
        "{}",
        error_of(&outcome)
    );
    assert_eq!(outcome.tests.len(), 1);
}

#[tokio::test]
async fn endless_timers_stop_without_a_timeout() {
    let engine = engine().with_idle_limit(Duration::from_millis(200));
    for source in [
        "setInterval(() => {}, 5);",
        "const again = () => setTimeout(again, 5); again();",
        "setInterval(() => {}, 1e6);",
    ] {
        let outcome = engine
            .run(unlimited(source), Arc::new(FakeHost::default()))
            .await;
        assert_timed_out(&outcome);
        assert!(
            error_of(&outcome).contains("clearInterval"),
            "{}",
            error_of(&outcome)
        );
    }
}

#[tokio::test]
async fn ordinary_timers_are_not_endless() {
    let engine = engine().with_idle_limit(Duration::from_millis(50));
    let host = Arc::new(FakeHost::default());
    let source = "const h = setInterval(() => {}, 5); setTimeout(() => { clearInterval(h); console.log('xong'); }, 250);";
    let outcome = engine.run(unlimited(source), host.clone()).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "xong");
}

#[tokio::test]
async fn interval_waiting_for_a_slow_request_is_not_endless() {
    let engine = engine().with_idle_limit(Duration::from_millis(50));
    let host = Arc::new(SlowHost::new(Some(Duration::from_millis(300))));
    let source =
        "const h = setInterval(() => {}, 5); pm.sendRequest('http://a/', () => clearInterval(h));";
    let outcome = engine.run(unlimited(source), host).await;
    assert_eq!(error_of(&outcome), "");
}

#[tokio::test]
async fn using_too_much_memory_is_an_error() {
    let engine = Engine::new(EngineConfig {
        memory_limit: 32 * 1024 * 1024,
        ..EngineConfig::default()
    })
    .unwrap();
    for source in [
        "pm.test('a', () => {}); const all = []; for (;;) all.push(new Array(1000).fill(1));",
        "pm.test('a', () => {}); globalThis.all = []; for (;;) globalThis.all.push(new Array(1000).fill(1));",
        "pm.test('a', () => {}); 'x'.repeat(500 * 1024 * 1024);",
        // Small pieces, so when it runs out there is no room even for the error message.
        "pm.test('a', () => {}); globalThis.list = null; for (;;) globalThis.list = { list: globalThis.list };",
        // All memory has been released by the time the error reaches the reporter.
        "pm.test('a', () => {}); let list = null; for (;;) list = { list };",
        "pm.test('a', () => {}); setTimeout(() => { let list = null; for (;;) list = { list }; });",
        "pm.test('a', () => {}); await null; const all = []; for (;;) all.push({});",
        "pm.test('a', () => {}); const again = () => Promise.resolve().then(again); again();",
    ] {
        let outcome = engine
            .run(script(source), Arc::new(FakeHost::default()))
            .await;
        assert!(
            error_of(&outcome).contains("memory"),
            "{source}: {}",
            error_of(&outcome)
        );
        assert_eq!(outcome.tests.len(), 1, "{source}");
    }
    let outcome = engine
        .run(
            script("pm.test('a', () => {});"),
            Arc::new(FakeHost::default()),
        )
        .await;
    assert_eq!(error_of(&outcome), "");
}

/// When memory runs out from countless small objects QuickJS has no room even for the error object, so it throws `null`.
#[tokio::test]
async fn filling_memory_with_small_objects_is_the_same_error() {
    for source in [
        "let list = null; for (;;) list = { list };",
        "const again = () => Promise.resolve().then(again); again();",
        "const all = []; for (;;) all.push([]);",
    ] {
        let mut script = script(source);
        script.timeout = Some(Duration::from_secs(60));
        let engine = Engine::new(EngineConfig {
            memory_limit: 32 * 1024 * 1024,
            ..EngineConfig::default()
        })
        .unwrap();
        let outcome = engine.run(script, Arc::new(FakeHost::default())).await;
        assert_eq!(
            error_of(&outcome),
            "InternalError: the script went over the memory limit (32 MB)",
            "{source}"
        );
    }
}

/// Built-ins running in C cannot be interrupted midway, so waiting for the script thread to stop is not possible.
#[tokio::test]
async fn slow_builtin_functions_do_not_hold_the_caller() {
    let source = "pm.test('đã xong', () => {});
        const list = new Uint8Array(200e6);
        const look = () => { for (let i = 0; i < 20; i += 1) list.indexOf(1); };
        for (;;) look();";
    let mut script = short(source);
    script.context.scopes.environment = support::scope(&[("k", json!(1))]);
    let before = script.context.scopes.clone();
    let started = Instant::now();
    let (outcome, _) = run_with(script, FakeHost::default()).await;
    assert_timed_out(&outcome);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(outcome.scopes, before);
    assert_eq!(
        outcome.tests.len(),
        1,
        "a test that has a result must not be lost"
    );
}

#[tokio::test]
async fn the_longest_timeout_is_accepted() {
    let mut script = script("pm.test('a', () => {});");
    script.timeout = Some(Duration::MAX);
    let (outcome, _) = run_with(script, FakeHost::default()).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(outcome.tests.len(), 1);
}

#[tokio::test]
async fn many_timers_without_a_timeout_stay_fast() {
    let source = "setTimeout(() => {
        for (let i = 0; i < 30000; i += 1) setTimeout(() => {}, 1);
    }, 1);";
    let (outcome, _) = run_with(unlimited(source), FakeHost::default()).await;
    assert_eq!(error_of(&outcome), "");
    assert!(
        outcome.elapsed < Duration::from_secs(3),
        "{:?}",
        outcome.elapsed
    );
}

struct CountedBody(Vec<u8>, Arc<AtomicUsize>);

impl AsRef<[u8]> for CountedBody {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for CountedBody {
    fn drop(&mut self) {
        self.1.fetch_sub(1, Ordering::Relaxed);
    }
}

/// A body is only kept while the script holds the response, or a script asking over and over would eat all the memory.
#[tokio::test]
async fn bodies_of_forgotten_responses_are_released() {
    let source = format!(
        "for (let i = 0; i < 100; i += 1) {{
            const response = await pm.sendRequest('{BASE}/x');
            if (response.code !== 404) throw new Error('sai');
            // With a cycle only the garbage collector can release it, and it does not know how heavy the body is.
            response.itself = response;
        }}"
    );
    let live = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let highest = Arc::clone(&most);
    let make_body = move || {
        highest.fetch_max(live.fetch_add(1, Ordering::Relaxed) + 1, Ordering::Relaxed);
        Bytes::from_owner(CountedBody(vec![b'a'; 4_000_000], Arc::clone(&live)))
    };
    let host = FakeHost {
        make_body: Some(Box::new(make_body)),
        ..FakeHost::default()
    };
    let (outcome, _) = run_with(script(&source), host).await;
    assert_eq!(error_of(&outcome), "");
    let most = most.load(Ordering::Relaxed);
    assert!(most < 30, "{most} bodies held at once, 4 MB each");
}

#[tokio::test]
async fn test_that_uses_too_much_memory_says_so() {
    for source in [
        "pm.test('a', () => { globalThis.l = []; for (;;) l.push('a' + l.length); });",
        "pm.test('a', () => { let list = null; for (;;) list = { list }; });",
        "pm.test('a', async () => { await null; const all = []; for (;;) all.push({}); });",
    ] {
        let (outcome, _) = run(source).await;
        let TestStatus::Failed(error) = &outcome.tests[0].status else {
            panic!("{:?}", outcome.tests);
        };
        assert!(error.message.contains("memory"), "{source}: {error}");
    }
}

#[tokio::test]
async fn throwing_null_is_not_a_memory_problem() {
    for source in [
        "throw null;",
        "Promise.reject(null);",
        "const a = new Array(1e5).fill({}); throw null;",
    ] {
        let (outcome, _) = run(source).await;
        assert_eq!(error_of(&outcome), "Error: null", "{source}");
    }
}

#[tokio::test]
async fn endless_recursion_is_an_error() {
    let (outcome, host) = run("function f() { return f() + 1; }
         try { f(); } catch (e) { console.log(e.name); }
         const deep = JSON.parse('['.repeat(5000) + ']'.repeat(5000));
         console.log(Array.isArray(deep));
         f();")
    .await;
    assert_eq!(host.printed(), "RangeError\ntrue");
    assert!(
        error_of(&outcome).contains("call stack"),
        "{}",
        error_of(&outcome)
    );
}

#[tokio::test]
async fn the_largest_stack_really_fits() {
    let engine = Engine::new(EngineConfig {
        stack_limit: usize::MAX,
        ..EngineConfig::default()
    })
    .unwrap();
    let source = "function f() { return f() + 1; } f();";
    let outcome = engine
        .run(script(source), Arc::new(FakeHost::default()))
        .await;
    assert!(
        error_of(&outcome).contains("call stack"),
        "{}",
        error_of(&outcome)
    );
}

#[test]
fn limits_too_small_to_run_anything_are_refused() {
    for config in [
        EngineConfig {
            memory_limit: 1024,
            ..EngineConfig::default()
        },
        EngineConfig {
            stack_limit: 1024,
            ..EngineConfig::default()
        },
    ] {
        assert!(Engine::new(config).is_err());
    }
}

#[tokio::test]
async fn unfinished_tests_fail_and_do_not_wait() {
    let started = Instant::now();
    let (outcome, _) = run("pm.test('không gọi done', (done) => {});
         pm.test('không xong', () => new Promise(() => {}));
         pm.test('tốt', () => {});")
    .await;
    assert!(started.elapsed() < Duration::from_secs(5));
    let results: Vec<_> = outcome
        .tests
        .iter()
        .map(|test| (&*test.name, test.status == TestStatus::Passed))
        .collect();
    let expected = [
        ("không gọi done", false),
        ("không xong", false),
        ("tốt", true),
    ];
    assert_eq!(results, expected);
}

#[tokio::test]
async fn test_still_running_at_the_timeout_fails() {
    let source =
        "setInterval(() => {}, 5); pm.test('chờ mãi', (done) => {}); pm.test('sau', () => {});";
    let (outcome, _) = run_with(short(source), FakeHost::default()).await;
    assert_timed_out(&outcome);
    let TestStatus::Failed(error) = &outcome.tests[0].status else {
        panic!("{:?}", outcome.tests);
    };
    assert_eq!(error.name, "TimeoutError");
    assert_eq!(outcome.tests[1].status, TestStatus::Passed);
}

#[tokio::test]
async fn waiting_for_a_promise_that_never_ends_is_an_error() {
    let (outcome, host) =
        run("console.log('trước'); await new Promise(() => {}); console.log('sau');").await;
    assert_eq!(host.printed(), "trước");
    assert!(
        error_of(&outcome).contains("Promise"),
        "{}",
        error_of(&outcome)
    );
}

/// The host reports when it and every unfinished piece of work have been dropped.
struct SlowHost {
    delay: Option<Duration>,
    started: Mutex<Option<oneshot::Sender<()>>>,
    dropped: Mutex<Option<oneshot::Sender<()>>>,
}

impl SlowHost {
    fn new(delay: Option<Duration>) -> Self {
        Self {
            delay,
            started: Mutex::default(),
            dropped: Mutex::default(),
        }
    }
}

impl Drop for SlowHost {
    fn drop(&mut self) {
        if let Some(dropped) = self.dropped.lock().unwrap().take() {
            let _ = dropped.send(());
        }
    }
}

#[async_trait]
impl Host for SlowHost {
    fn console(&self, _level: LogLevel, _values: Vec<Value>) {
        if let Some(started) = self.started.lock().unwrap().take() {
            let _ = started.send(());
        }
    }

    async fn send_request(&self, _request: Value) -> Result<SendReply, HostError> {
        match self.delay {
            Some(delay) => tokio::time::sleep(delay).await,
            None => std::future::pending().await,
        }
        Ok(SendReply {
            response: response("{}"),
            cookies: vec![],
        })
    }

    async fn run_request(&self, _: RunCall) -> RunReply {
        panic!("the host failed");
    }

    async fn cookies(&self, _: CookieCall) -> Result<Vec<CookieView>, HostError> {
        Ok(vec![])
    }

    async fn vault(&self, _: VaultCall) -> Result<Option<String>, HostError> {
        Ok(None)
    }
}

#[tokio::test]
async fn work_started_before_skipping_is_waited_for_until_the_timeout() {
    let source = "pm.sendRequest('http://a/'); pm.execution.skipRequest();";
    for (delay, error) in [
        (Some(Duration::from_millis(50)), ""),
        (
            None,
            "TimeoutError: script \"Đăng nhập\" ran for more than 300ms and was stopped while still waiting for a request called before skipRequest()",
        ),
    ] {
        let mut script = short(source);
        script.phase = Phase::PreRequest;
        let outcome = engine().run(script, Arc::new(SlowHost::new(delay))).await;
        assert!(outcome.skip_request);
        assert_eq!(error_of(&outcome), error);
    }
}

#[tokio::test]
async fn time_spent_waiting_for_the_user_is_not_counted() {
    let engine = engine();
    let environment = engine.environment();
    let host = Arc::new(SlowHost::new(Some(Duration::from_millis(900))));
    let source = "pm.sendRequest('http://a/', () => pm.test('xong', () => {}));";
    let asking = async {
        let _hold = environment.hold();
        tokio::time::sleep(Duration::from_millis(800)).await;
    };
    let (outcome, ()) = tokio::join!(environment.run(short(source), host), asking);
    assert_eq!(error_of(&outcome), "");
    assert_eq!(outcome.tests.len(), 1);
    // After the answer the time limit runs again.
    let host = Arc::new(SlowHost::new(None));
    assert_timed_out(&environment.run(short(source), host).await);
}

#[tokio::test]
async fn dropping_the_future_stops_the_script() {
    for source in [
        "console.log('chạy'); for (;;);",
        "console.log('chạy'); setInterval(() => {}, 1);",
        "console.log('chạy'); await pm.sendRequest('http://a/');",
    ] {
        let (started, has_started) = oneshot::channel();
        let (dropped, is_dropped) = oneshot::channel();
        let host = SlowHost::new(None);
        *host.started.lock().unwrap() = Some(started);
        *host.dropped.lock().unwrap() = Some(dropped);
        let engine = engine();
        {
            let running = engine.run(unlimited(source), Arc::new(host));
            tokio::pin!(running);
            tokio::select! {
                _ = &mut running => panic!("this script does not finish by itself"),
                started = has_started => started.unwrap(),
            }
        }
        // The script thread is the last place still holding the host.
        tokio::time::timeout(Duration::from_secs(5), is_dropped)
            .await
            .expect("the script is still running after the future was dropped")
            .unwrap();
    }
}

#[tokio::test]
async fn panic_in_the_host_becomes_a_script_error() {
    let source = "try { await pm.execution.runRequest('a'); } catch (e) { pm.environment.set('e', e.message); }";
    let outcome = engine()
        .run(script(source), Arc::new(SlowHost::new(None)))
        .await;
    assert_eq!(error_of(&outcome), "");
    assert!(outcome.scopes.environment.get("e").is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn scripts_run_side_by_side_without_sharing_anything() {
    let engine = Arc::new(engine());
    let runs: Vec<_> = (0..20)
        .map(|n| {
            let engine = Arc::clone(&engine);
            tokio::spawn(async move {
                let source = format!(
                    "console.log(typeof globalThis.leak, typeof Array.prototype.leak);
                     globalThis.leak = {n}; Array.prototype.leak = 1;
                     await new Promise((r) => setTimeout(r, 20));
                     console.log(globalThis.leak);"
                );
                let host = Arc::new(FakeHost::default());
                engine.run(script(&source), host.clone()).await;
                assert_eq!(host.printed(), format!("undefined undefined\n{n}"));
            })
        })
        .collect();
    for run in runs {
        run.await.unwrap();
    }
}
