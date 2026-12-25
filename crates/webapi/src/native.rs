//! Phần tính toán viết bằng Rust mà các file trong `js/src` gọi tới.

use rquickjs::{Ctx, Exception, Object, Result, TypedArray};

mod compression;
mod crypto;
mod encoding;
mod url;

pub type Bytes<'js> = TypedArray<'js, u8>;

pub fn group<'js>(ctx: &Ctx<'js>, name: &str) -> Result<Object<'js>> {
    match name {
        "compression" => compression::functions(ctx),
        "crypto" => crypto::functions(ctx),
        "crypto_keys" => crypto::keys::functions(ctx),
        "encoding" => encoding::functions(ctx),
        "url" => url::functions(ctx),
        _ => Err(Exception::throw_reference(
            ctx,
            &format!("Không có nhóm hàm \"{name}\""),
        )),
    }
}

/// Chép ra, vì trong lúc Rust còn giữ tham chiếu thì JavaScript vẫn có thể sửa hoặc tách vùng nhớ đó.
#[allow(unsafe_code)]
fn read(ctx: &Ctx<'_>, array: &Bytes<'_>) -> Result<Vec<u8>> {
    // SAFETY: không có mã JavaScript nào chạy giữa lúc mượn và lúc chép xong.
    match unsafe { array.as_bytes() } {
        Some(bytes) => Ok(bytes.to_vec()),
        None => Err(Exception::throw_type(
            ctx,
            "Vùng nhớ của dữ liệu đã bị chuyển đi nơi khác",
        )),
    }
}

/// Chép vào vùng nhớ của QuickJS, để dữ liệu được tính vào giới hạn bộ nhớ của script.
fn write<'js>(ctx: &Ctx<'js>, bytes: &[u8]) -> Result<Bytes<'js>> {
    TypedArray::new_copy(ctx.clone(), bytes)
}
