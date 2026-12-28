// Each test file compiles on its own and only uses part of this module.
#![allow(dead_code)]

use rquickjs::{CatchResultExt, Context, Ctx, Object, Runtime};

const TIMERS: &str = include_str!("timers.js");
const PRELUDE: &str = include_str!("prelude.js");
const KEYS: &str = include_str!("keys.json");
/// A minimal `require`, following the convention of `MODULE_REGISTRY`.
const REQUIRE: &str = "
const __loaded = new Map();
function require(name) {
  if (__loaded.has(name)) return __loaded.get(name);
  const module = { exports: {} };
  __s1postModules[name](module, module.exports, require);
  __loaded.set(name, module.exports);
  return module.exports;
}
";

pub fn context() -> Context {
    Context::full(&Runtime::new().unwrap()).unwrap()
}

/// Installs everything into a new context and runs the body of an async function. Returns the value
/// as the text `show` prints.
pub fn run(body: &str) -> String {
    run_in(&context(), body)
}

pub fn run_in(context: &Context, body: &str) -> String {
    context.with(|ctx| {
        s1post_webapi::install(&ctx).catch(&ctx).unwrap();
        eval(&ctx, TIMERS);
        eval(&ctx, &format!("{PRELUDE}{REQUIRE}const KEYS = {KEYS};"));
        finish(&ctx, body)
    })
}

pub fn eval(ctx: &Ctx<'_>, source: &str) {
    ctx.eval::<(), _>(source)
        .catch(ctx)
        .unwrap_or_else(|e| panic!("{e}\n{source}"));
}

fn finish(ctx: &Ctx<'_>, body: &str) -> String {
    eval(
        ctx,
        &format!(
            "globalThis.__result = {{}}; (async () => {{{body}\n}})().then(show, e => 'THROW ' + show(e) + (e?.stack ?? ''))\
             .then(text => {{ __result.text = text; }});"
        ),
    );
    loop {
        if let Err(error) = ctx.drain_jobs() {
            let error = error.into_value(ctx).unwrap();
            return format!(
                "MICROTASK {}",
                error.get::<rquickjs::Coerced<String>>().unwrap().0
            );
        }
        let result: Object = ctx.globals().get("__result").unwrap();
        if let Some(text) = result.get::<_, Option<String>>("text").unwrap() {
            return text;
        }
        if !ctx.eval::<bool, _>("__tick()").catch(ctx).unwrap() {
            return "HUNG: no work left while the Promise is still pending".into();
        }
    }
}
