//! Several scripts run in turn in one environment: what carries over to the next, and when a new environment is needed.

mod support;

use std::{sync::Arc, time::Duration};

use s1post_core::Scope;
use s1post_script::{Engine, EngineConfig, Environment, Host, Outcome, Script, TestStatus};
use serde_json::json;
use support::{FakeHost, before_request, engine, error_of, response, script};

struct Runs {
    environment: Environment,
    host: Arc<FakeHost>,
}

impl Runs {
    fn new(engine: &Engine) -> Self {
        Self {
            environment: engine.environment(),
            host: Arc::default(),
        }
    }

    async fn run(&self, script: Script) -> Outcome {
        let host = Arc::clone(&self.host) as Arc<dyn Host>;
        self.environment.run(script, host).await
    }

    /// Runs and prints one value. Returns what was printed.
    async fn read(&self, value: &str) -> String {
        self.host.console.lock().unwrap().clear();
        let outcome = self.run(script(&format!("console.log({value})"))).await;
        assert_eq!(error_of(&outcome), "");
        self.host.printed()
    }
}

fn small_engine() -> Engine {
    Engine::new(EngineConfig {
        memory_limit: 32 * 1024 * 1024,
        ..EngineConfig::default()
    })
    .unwrap()
}

#[tokio::test]
async fn each_engine_run_has_its_own_environment() {
    let engine = engine();
    let runs = Runs::new(&engine);
    runs.run(script("shared = 1;")).await;
    assert_eq!(runs.read("typeof shared").await, "number");
    assert_eq!(Runs::new(&engine).read("typeof shared").await, "undefined");
}

/// A script function keeps everything it uses, so it is only released once the whole environment is closed.
#[tokio::test]
async fn an_environment_gives_everything_back_when_dropped() {
    let runs = Runs::new(&engine());
    runs.run(script("later = () => pm.test('sau', () => {});"))
        .await;
    let host = Arc::downgrade(&runs.host);
    drop(runs);
    for _ in 0..200 {
        if host.strong_count() == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the dropped environment still holds the host");
}

#[tokio::test]
async fn stopped_scripts_leave_a_clean_environment() {
    let short = Some(Duration::from_millis(200));
    for source in [
        "for (;;);",
        "setInterval(() => {}, 5);",
        "const again = () => Promise.resolve().then(again); again();",
        "let list = null; for (;;) list = { list };",
        "let list = null; try { for (;;) list = { list }; } catch {}",
        "let list = null; setTimeout(() => { for (;;) list = { list }; }, 1);",
    ] {
        let runs = Runs::new(&small_engine());
        runs.run(script("shared = 1;")).await;
        let mut stopped = script(&format!("pm.environment.set('kept', shared); {source}"));
        stopped.timeout = if source.contains("list") {
            Some(Duration::from_secs(30))
        } else {
            short
        };
        let outcome = runs.run(stopped).await;
        assert_ne!(error_of(&outcome), "", "{source}");
        assert_eq!(
            outcome.scopes.environment.get("kept"),
            Some(&json!(1)),
            "{source}"
        );
        assert_eq!(outcome.lost_globals, ["shared"], "{source}");
        assert_eq!(runs.read("typeof shared").await, "undefined", "{source}");
    }
}

/// With globals holding nearly all the memory, a later script fails too although it uses very little.
#[tokio::test]
async fn an_environment_filled_by_globals_is_replaced() {
    let runs = Runs::new(&small_engine());
    let fill = "kept = typeof kept === 'undefined' ? [] : kept; kept.push(String(Math.random()).padEnd(6e6, 'ab'));";
    let mut outcome = runs.run(script(fill)).await;
    for _ in 0..8 {
        if outcome.error.is_some() {
            break;
        }
        assert!(outcome.lost_globals.is_empty());
        outcome = runs.run(script(fill)).await;
    }
    assert_eq!(
        error_of(&outcome),
        "InternalError: the script went over the memory limit (32 MB), globals left by earlier scripts included"
    );
    assert_eq!(outcome.lost_globals, ["kept"]);
    let small = "const rows = []; for (let i = 0; i < 20000; i += 1) rows.push({ i });";
    assert_eq!(error_of(&runs.run(script(small)).await), "");
    assert_eq!(runs.read("typeof kept").await, "undefined");
}

/// A refused oversized block only breaks that script; the environment stays.
#[tokio::test]
async fn a_refused_large_block_does_not_cost_the_environment() {
    let runs = Runs::new(&small_engine());
    let outcome = runs.run(script("shared = 1; new Uint8Array(1e9);")).await;
    assert_eq!(
        error_of(&outcome),
        "InternalError: the script went over the memory limit (32 MB)"
    );
    assert!(outcome.lost_globals.is_empty());
    assert_eq!(runs.read("typeof shared").await, "number");
}

#[tokio::test]
async fn the_idle_limit_also_opens_a_new_environment() {
    let engine = engine().with_idle_limit(Duration::from_millis(100));
    let runs = Runs::new(&engine);
    let mut endless = script("shared = 1; setInterval(() => {}, 5);");
    endless.timeout = None;
    assert!(error_of(&runs.run(endless).await).contains("setInterval"));
    assert_eq!(runs.read("typeof shared").await, "undefined");
}

/// Each built-in in turn is broken by an earlier script. The later one must still report its tests and variables right.
#[tokio::test]
async fn builtins_broken_by_an_earlier_script_do_not_reach_the_next_report() {
    let targets = "[Object, Array, String, Number, Promise, Math, JSON, Reflect, Object.prototype, Array.prototype,
        String.prototype, Function.prototype, Map.prototype, Set.prototype, Promise.prototype, RegExp.prototype]";
    let count = format!("{targets}.reduce((all, it) => all + Reflect.ownKeys(it).length, 0)");
    let count: usize = Runs::new(&engine()).read(&count).await.parse().unwrap();
    assert!(count > 250, "{count}");
    for at in 0..count {
        let runs = Runs::new(&engine());
        let source = format!(
            "const all = {targets}.flatMap((it) => Reflect.ownKeys(it).map((key) => [it, key]));
             const [target, key] = all[{at}];
             pm.environment.set('name', String(key));
             if (typeof target[key] === 'function') target[key] = () => {{ throw new Error('hỏng'); }};"
        );
        let scopes = runs.run(script(&source)).await.scopes;
        let name = scopes.environment.get("name").unwrap();
        let outcome = runs.run(script("1;")).await;
        assert_eq!(error_of(&outcome), "", "{name}");
        let source = "pm.test('đạt', () => {}); pm.environment.set('a', 1);";
        let outcome = runs.run(script(source)).await;
        // The script may fail with a broken function, but must not report a pass while losing a variable.
        if error_of(&outcome).is_empty() {
            assert_eq!(outcome.tests.len(), 1, "{name}");
            assert_eq!(outcome.tests[0].status, TestStatus::Passed, "{name}");
            assert_eq!(
                outcome.scopes.environment.get("a"),
                Some(&json!(1)),
                "{name}"
            );
        }
    }
}

#[tokio::test]
async fn an_environment_broken_beyond_use_is_replaced() {
    let runs = Runs::new(&engine());
    runs.run(script("shared = 1; Object.prototype.get = 1;"))
        .await;
    let outcome = runs
        .run(script("pm.environment.set('a', typeof shared);"))
        .await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(
        outcome.scopes.environment.get("a"),
        Some(&json!("undefined"))
    );
}

#[tokio::test]
async fn work_left_by_a_skipped_script_never_runs() {
    let runs = Runs::new(&engine());
    let source = "left = []; setTimeout(() => left.push('timer'), 1);
        const step = () => { left.push('bước'); return Promise.resolve().then(() => console.log('lạc')); };
        Promise.resolve().then(step).then(step);
        pm.execution.skipRequest();";
    let outcome = runs.run(before_request(source)).await;
    assert!(outcome.skip_request);
    assert_eq!(runs.host.printed(), "");
    let source = "setTimeout(() => console.log('xong'), 30);";
    runs.run(script(source)).await;
    assert_eq!(runs.host.printed(), "xong");
}

/// A shared function defined in an earlier script must work for the script calling it.
#[tokio::test]
async fn functions_of_an_earlier_script_work_for_the_one_that_calls_them() {
    let runs = Runs::new(&engine());
    let shared = "sleep = (ms) => new Promise((done) => setTimeout(done, ms));
        every = (count) => new Promise((done) => { const id = setInterval(() => { count -= 1; if (!count) { clearInterval(id); done(); } }, 1); });
        send = async () => (await pm.sendRequest('http://127.0.0.1:4242/x')).code;
        cookie = () => pm.cookies.jar().getAll('http://a/');";
    runs.run(script(shared)).await;
    let source = "pm.test('dùng', async () => {
            await sleep(5); await every(3); console.log(await send(), (await cookie()).count());
        });";
    let outcome = runs.run(script(source)).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(outcome.tests[0].status, TestStatus::Passed);
    assert_eq!(runs.host.printed(), "404 0");
}

/// From 2^53 JavaScript rounds, so only variables the script sets itself go through it.
#[tokio::test]
async fn long_integers_keep_every_digit_unless_the_script_sets_them() {
    let long = || {
        Scope {
        values: serde_json::from_str(
            r#"[{ "key": "id", "value": 12345678901234567890 }, { "key": "off", "value": 9007199254740993, "disabled": true }]"#,
        )
        .unwrap(),
        ..Scope::default()
    }
    };
    for change in [
        "scope.set('other', 1);",
        "scope.unset('none');",
        "scope.values.each(() => {});",
    ] {
        let source = format!(
            "for (const scope of [pm.environment, pm.globals, pm.collectionVariables, pm.variables]) {{ scope.get('id'); {change} }}"
        );
        let mut script = script(&source);
        let scopes = &mut script.context.scopes;
        for scope in [
            &mut scopes.environment,
            &mut scopes.globals,
            &mut scopes.collection,
            &mut scopes.local,
        ] {
            *scope = long();
        }
        let outcome = Runs::new(&engine()).run(script).await;
        assert_eq!(error_of(&outcome), "");
        let scopes = outcome.scopes;
        for scope in [
            scopes.environment,
            scopes.globals,
            scopes.collection,
            scopes.local,
        ] {
            assert_eq!(scope.values[..2], long().values, "{change}");
        }
    }
}

/// Reading JSON costs many times its bytes, so the limit has to grow with the response.
#[tokio::test]
async fn a_large_response_gets_the_memory_it_needs() {
    let row = r#"{"id":1,"name":"x","tags":[1,2],"at":{"a":1}},"#;
    let mut body = String::from("[");
    body.push_str(&row.repeat(6 * 1024 * 1024 / row.len()));
    body.push_str("0]");
    let runs = Runs::new(&small_engine());
    for _ in 0..3 {
        let mut script = script("rows = pm.response.json(); pm.environment.set('n', rows.length);");
        script.context.response = Some(response(&body));
        let outcome = runs.run(script).await;
        assert_eq!(error_of(&outcome), "");
        assert!(outcome.scopes.environment.get("n").is_some());
    }
}

#[tokio::test]
async fn garbage_of_finished_scripts_does_not_fill_the_memory() {
    let runs = Runs::new(&small_engine());
    for at in 0..40 {
        let source = "kept = 'còn'; const rows = []; rows.self = rows; pm.rows = rows;
            for (let i = 0; i < 60000; i += 1) rows.push({ i });";
        let outcome = runs.run(script(source)).await;
        assert_eq!(error_of(&outcome), "", "run {at}");
    }
    assert_eq!(
        runs.read("kept").await,
        "còn",
        "it must still be one environment"
    );
}
