//! The script and webapi crates are written separately but always run together in the application.

mod support;

use std::{sync::Arc, time::Duration};

use s1post_script::{Engine, EngineConfig, Host, MODULE_REGISTRY, Outcome, Script};
use support::{FakeHost, error_of, script};

async fn run_script(script: Script) -> (Outcome, Arc<FakeHost>) {
    let engine = Engine::new(EngineConfig {
        extensions: vec![s1post_webapi::install],
        ..EngineConfig::default()
    })
    .unwrap();
    let host = Arc::new(FakeHost::default());
    let outcome = engine.run(script, Arc::clone(&host) as Arc<dyn Host>).await;
    (outcome, host)
}

async fn run(source: &str) -> (Outcome, Arc<FakeHost>) {
    run_script(script(source)).await
}

#[test]
fn both_crates_agree_on_the_module_table() {
    assert_eq!(MODULE_REGISTRY, s1post_webapi::MODULE_REGISTRY);
}

#[tokio::test]
async fn every_documented_module_loads() {
    let (outcome, host) = run("const names = ['ajv', 'atob', 'assert', 'backbone', 'btoa', 'buffer', 'chai', 'cheerio',
            'crypto-js', 'csv-parse/lib/sync', 'events', 'json', 'lodash', 'moment', 'path', 'postman-collection', 'punycode',
            'querystring', 'stream', 'string_decoder', 'timers', 'tv4', 'url', 'util', 'uuid', 'xml2js'];
         console.log(names.filter((name) => !require(name)).length);")
    .await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "0");
}

/// The `AbortSignal` deadline does not keep the script running once everything else is done.
#[tokio::test]
async fn unused_abort_timeout_does_not_hold_the_script() {
    let source = "const signal = AbortSignal.timeout(15000); await pm.sendRequest('http://127.0.0.1:4242/x');
         pm.test('chờ timer thường', (done) => setTimeout(done, 5)); console.log(signal.aborted);";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "false");
    assert_eq!(outcome.tests.len(), 1);
    assert!(
        outcome.elapsed < Duration::from_secs(5),
        "{:?}",
        outcome.elapsed
    );
}

#[tokio::test]
async fn abort_timeout_still_fires_while_the_script_waits_for_it() {
    let source = "const signal = AbortSignal.timeout(20);
         await new Promise((done) => signal.addEventListener('abort', done)); console.log(signal.reason.name);";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "TimeoutError");
}

/// Miscounting background timers would make a script count as done while ordinary timers remain.
#[tokio::test]
async fn timers_left_after_an_abort_timeout_still_run() {
    let source = "AbortSignal.timeout(5); AbortSignal.timeout(15000);
         setTimeout(() => setTimeout(() => pm.environment.set('late', 1), 20), 20);";
    let (outcome, _) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(outcome.scopes.environment.values.len(), 1);
}

#[tokio::test]
async fn standard_url_objects_can_be_sent() {
    let source = "const url = new URL('http://127.0.0.1:4242/x?a=1');
         console.log((await pm.sendRequest({ url })).code);";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "404");
    let sent = host.sent.lock().unwrap();
    assert_eq!(sent[0]["url"]["raw"], "http://127.0.0.1:4242/x?a=1");
}

/// A script has no way out other than the Host functions.
#[tokio::test]
async fn system_modules_are_out_of_reach() {
    let source = "const found = [];
        for (const name of ['fs', 'net', 'http', 'https', 'child_process', 'os', 'process', 'vm', 'worker_threads', 'module',
            'node:fs', 'std', 'qjs:std', 'qjs:os', '/etc/hosts', './x', '#main', 'vendor/lodash', '__proto__', 'constructor']) {
            try { require(name); found.push('require ' + name); } catch {}
            try { const loaded = await import(name); if (typeof loaded.default !== 'function') found.push('import ' + name); } catch {}
        }
        for (const name of ['std', 'os', 'bjson', 'print', 'scriptArgs', 'load', 'fetch', 'XMLHttpRequest', 'WebSocket', 'Deno', 'Bun']) {
            if (typeof globalThis[name] !== 'undefined') found.push('global ' + name);
        }
        console.log(found.join());";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "");
}
