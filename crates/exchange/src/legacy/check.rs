//! Check a script after translation.

use rquickjs::{CatchResultExt, Context, Function, Runtime};

/// Compile only, run nothing. `None` when the code is syntactically valid.
pub fn syntax_error(code: &str) -> Option<String> {
    let context = Runtime::new()
        .and_then(|runtime| Context::full(&runtime))
        .ok()?;
    context.with(|ctx| {
        // Scripts run inside an async function, so a top-level `await` is valid.
        let compile: Function = ctx.eval("(async () => {}).constructor").ok()?;
        let compiled = compile.call::<_, Function>((code,)).catch(&ctx);
        compiled.err().map(|error| {
            error
                .to_string()
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned()
        })
    })
}
