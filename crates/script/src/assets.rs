//! Precompiled JavaScript built into the program.

use rquickjs::{Ctx, Function, Module};

include!(concat!(env!("OUT_DIR"), "/modules.rs"));

/// Returns the `(module, exports, require) => void` function of a file, or `None` when there is no such file.
pub(crate) fn load<'js>(ctx: &Ctx<'js>, name: &str) -> rquickjs::Result<Option<Function<'js>>> {
    let Ok(at) = MODULES.binary_search_by(|(known, _)| (*known).cmp(name)) else {
        return Ok(None);
    };
    let bytes: &'static [u8] = MODULES[at].1;
    // SAFETY: build.rs produced this bytecode with exactly the linked QuickJS version, and the memory lives for the
    // whole program as QuickJS requires, because the functions run directly on it.
    #[allow(unsafe_code)]
    let module = unsafe { Module::load(ctx.clone(), bytes) }?;
    let (module, evaluated) = module.eval()?;
    evaluated.finish::<()>()?;
    module.get("default").map(Some)
}
