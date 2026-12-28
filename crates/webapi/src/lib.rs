//! Web objects and Node-style modules for scripts: `URL`, `TextEncoder`, `crypto.subtle`, `Buffer`,
//! `util`…

use rquickjs::{
    Ctx, Function, Object, Result,
    context::{Intrinsic, intrinsic},
};

mod bundle;
mod native;

/// Name of the global holding the modules `require()` looks up.
///
/// Its value is an object from module name to a `(module, exports, require) => void` function. The
/// function only runs when a script first calls `require`. The `s1post-script` crate creates the
/// object; if it is missing, `install` creates it.
pub const MODULE_REGISTRY: &str = "__s1postModules";

/// Installs every web object and Node module into a new context.
///
/// Called for every script so it has to be fast: the heavy part is only loaded when a script first
/// uses it.
pub fn install<'js>(ctx: &Ctx<'js>) -> Result<()> {
    restore_dom_exception(ctx)?;

    // These two functions are the whole path from JavaScript into Rust. A script cannot reach them,
    // and behind them there is only computation: no files, network or processes.
    let load = Function::new(ctx.clone(), |ctx: Ctx<'js>, name: String| {
        bundle::load(&ctx, &name)
    })?;
    let native = Function::new(ctx.clone(), |ctx: Ctx<'js>, group: String| {
        native::group(&ctx, &group)
    })?;

    let module = Object::new(ctx.clone())?;
    let boot: Function = bundle::load(ctx, "boot")?;
    boot.call::<_, ()>((module.clone(),))?;
    let boot: Function = module.get("exports")?;
    boot.call((ctx.globals(), load, native, MODULE_REGISTRY))
}

/// QuickJS 0.18 only creates `DOMException` for the first context of each runtime. In later
/// contexts, `atob` and every web-style error would throw an object without a prototype.
#[allow(unsafe_code)]
fn restore_dom_exception(ctx: &Ctx<'_>) -> Result<()> {
    if !ctx.globals().contains_key("DOMException")? {
        // SAFETY: the context is alive for the whole call, and this function only adds the missing
        // class to it.
        unsafe { intrinsic::DOMException::add_intrinsic(ctx.as_raw()) };
    }
    Ok(())
}
