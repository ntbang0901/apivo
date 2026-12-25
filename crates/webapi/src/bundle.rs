//! Mã JavaScript đã biên dịch sẵn lúc build.

use rquickjs::{Ctx, Exception, Function, Module, Result};

include!(concat!(env!("OUT_DIR"), "/bundles.rs"));

/// Nạp một file trong `js/` thành hàm `(module, exports, require, native) => void`.
#[allow(unsafe_code)]
pub fn load<'js>(ctx: &Ctx<'js>, name: &str) -> Result<Function<'js>> {
    let Ok(at) = BUNDLES.binary_search_by_key(&name, |(n, _)| n) else {
        return Err(Exception::throw_reference(
            ctx,
            &format!("Không có module \"{name}\""),
        ));
    };
    // SAFETY: bytecode do build.rs ghi ra bằng đúng phiên bản QuickJS này, và nằm trong bộ nhớ tĩnh nên không bị giải phóng.
    let module = unsafe { Module::load(ctx.clone(), BUNDLES[at].1)? };
    let (module, done) = module.eval()?;
    done.finish::<()>()?;
    module.get("default")
}
