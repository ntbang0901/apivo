//! Crate khác thêm module và biến toàn cục cho script.

mod support;

use std::sync::Arc;

use rquickjs::Ctx;
use s1post_script::{Engine, EngineConfig, Extension, MODULE_REGISTRY, Outcome};
use support::{FakeHost, error_of, script};

async fn run_with(extensions: Vec<Extension>, source: &str) -> (Outcome, Arc<FakeHost>) {
    let engine = Engine::new(EngineConfig {
        extensions,
        ..EngineConfig::default()
    })
    .unwrap();
    let host = Arc::new(FakeHost::default());
    let outcome = engine.run(script(source), host.clone()).await;
    (outcome, host)
}

fn greetings(ctx: &Ctx<'_>) -> rquickjs::Result<()> {
    ctx.eval::<(), _>(format!(
        "globalThis.loads = 0;
         globalThis.{MODULE_REGISTRY}.greet = (module, exports, require) => {{
           loads += 1;
           module.exports = {{ hello: (n) => 'chào ' + n, lodash: require('lodash').VERSION }};
         }};"
    ))
}

fn fake_buffer(ctx: &Ctx<'_>) -> rquickjs::Result<()> {
    ctx.eval::<(), _>(
        "globalThis.Buffer = { from: (data, offset, length) => ({ isBuffer: true, length }) };",
    )
}

fn broken(ctx: &Ctx<'_>) -> rquickjs::Result<()> {
    ctx.eval::<(), _>("throw new Error('phần mở rộng hỏng')")
}

#[tokio::test]
async fn module_is_loaded_once_and_only_when_required() {
    let source = "console.log(loads); const g = require('greet'); require('greet');
        console.log(g.hello('a'), g.lodash, loads);";
    let (outcome, host) = run_with(vec![greetings], source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "0\nchào a 4.18.1 1");
}

#[tokio::test]
async fn response_stream_is_a_buffer_when_there_is_one() {
    let source = "console.log(pm.response.stream.isBuffer, pm.response.stream.length);";
    let (_, host) = run_with(vec![fake_buffer], source).await;
    assert_eq!(host.printed(), "true 11");
}

#[tokio::test]
async fn without_extensions_the_missing_module_is_named() {
    let (outcome, host) = run_with(
        vec![],
        "console.log(pm.response.stream.length); require('buffer');",
    )
    .await;
    assert_eq!(host.printed(), "11");
    assert_eq!(error_of(&outcome), "Error: Cannot find module 'buffer'");
}

#[tokio::test]
async fn failing_extension_is_reported_and_the_engine_survives() {
    let (outcome, _) = run_with(vec![broken], "pm.test('a', () => {});").await;
    assert_eq!(error_of(&outcome), "Error: phần mở rộng hỏng");
    assert!(outcome.tests.is_empty());
}
