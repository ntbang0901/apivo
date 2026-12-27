//! Kiểm script sau khi dịch.

use rquickjs::{CatchResultExt, Context, Function, Runtime};

/// Chỉ biên dịch, không chạy gì. `None` khi đoạn code đúng cú pháp.
pub fn syntax_error(code: &str) -> Option<String> {
    let context = Runtime::new()
        .and_then(|runtime| Context::full(&runtime))
        .ok()?;
    context.with(|ctx| {
        // Script chạy trong hàm async, nên `await` ở ngoài cùng là đúng.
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
