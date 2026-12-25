//! Các đối tượng web và module kiểu Node cho script: `URL`, `TextEncoder`, `crypto.subtle`, `Buffer`, `util`…

use rquickjs::{
    Ctx, Function, Object, Result,
    context::{Intrinsic, intrinsic},
};

mod bundle;
mod native;

/// Tên biến toàn cục giữ các module mà `require()` tìm tới.
///
/// Giá trị là object: tên module sang hàm `(module, exports, require) => void`. Hàm chỉ chạy khi script gọi
/// `require` lần đầu. Crate `s1post-script` tạo object này; nếu chưa có thì `install` tự tạo.
pub const MODULE_REGISTRY: &str = "__s1postModules";

/// Cài mọi đối tượng web và module Node vào một context mới.
///
/// Gọi cho từng script nên phải nhanh: phần nặng chỉ được nạp khi script dùng tới lần đầu.
pub fn install<'js>(ctx: &Ctx<'js>) -> Result<()> {
    restore_dom_exception(ctx)?;

    // Hai hàm này là toàn bộ đường từ JavaScript sang Rust. Script không chạm tới được chúng, và phía sau chúng
    // cũng chỉ có tính toán: không có file, mạng hay tiến trình.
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

/// QuickJS 0.18 chỉ tạo `DOMException` cho context đầu tiên của mỗi runtime. Ở các context sau, `atob` và mọi lỗi kiểu
/// web sẽ ném ra một object không có prototype.
#[allow(unsafe_code)]
fn restore_dom_exception(ctx: &Ctx<'_>) -> Result<()> {
    if !ctx.globals().contains_key("DOMException")? {
        // SAFETY: context còn sống trong suốt lời gọi, và hàm này chỉ thêm class còn thiếu vào nó.
        unsafe { intrinsic::DOMException::add_intrinsic(ctx.as_raw()) };
    }
    Ok(())
}
