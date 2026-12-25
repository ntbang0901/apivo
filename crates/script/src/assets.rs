//! Mã JavaScript đã biên dịch sẵn, nằm trong chương trình.

use rquickjs::{Ctx, Function, Module};

include!(concat!(env!("OUT_DIR"), "/modules.rs"));

/// Trả về hàm `(module, exports, require) => void` của một file, hoặc `None` khi không có file đó.
pub(crate) fn load<'js>(ctx: &Ctx<'js>, name: &str) -> rquickjs::Result<Option<Function<'js>>> {
    let Ok(at) = MODULES.binary_search_by(|(known, _)| (*known).cmp(name)) else {
        return Ok(None);
    };
    let bytes: &'static [u8] = MODULES[at].1;
    // SAFETY: build.rs tạo ra bytecode này bằng đúng phiên bản QuickJS đang liên kết, và bộ nhớ sống suốt
    // chương trình như QuickJS đòi hỏi, vì hàm chạy thẳng trên vùng nhớ đó.
    #[allow(unsafe_code)]
    let module = unsafe { Module::load(ctx.clone(), bytes) }?;
    let (module, evaluated) = module.eval()?;
    evaluated.finish::<()>()?;
    module.get("default").map(Some)
}
