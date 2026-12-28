//! JavaScript compiled ahead at build time.

use rquickjs::{Ctx, Exception, Function, Module, Result};

include!(concat!(env!("OUT_DIR"), "/bundles.rs"));

/// Loads a file under `js/` as a function `(module, exports, require, native) => void`.
#[allow(unsafe_code)]
pub fn load<'js>(ctx: &Ctx<'js>, name: &str) -> Result<Function<'js>> {
    let Ok(at) = BUNDLES.binary_search_by_key(&name, |(n, _)| n) else {
        return Err(Exception::throw_reference(
            ctx,
            &format!("there is no module \"{name}\""),
        ));
    };
    // SAFETY: the bytecode was written by build.rs with this very QuickJS version and lives in
    // static memory, so it is never freed.
    let module = unsafe { Module::load(ctx.clone(), BUNDLES[at].1)? };
    let (module, done) = module.eval()?;
    done.finish::<()>()?;
    module.get("default")
}
