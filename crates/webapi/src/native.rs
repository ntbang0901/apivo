//! The computation written in Rust that the files in `js/src` call into.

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
            &format!("there is no function group \"{name}\""),
        )),
    }
}

/// Copied, because while Rust holds a reference JavaScript could still change or detach the memory.
#[allow(unsafe_code)]
fn read(ctx: &Ctx<'_>, array: &Bytes<'_>) -> Result<Vec<u8>> {
    // SAFETY: no JavaScript runs between borrowing and finishing the copy.
    match unsafe { array.as_bytes() } {
        Some(bytes) => Ok(bytes.to_vec()),
        None => Err(Exception::throw_type(
            ctx,
            "the data's memory has been transferred elsewhere",
        )),
    }
}

/// Copies into QuickJS memory, so the data counts against the script's memory limit.
fn write<'js>(ctx: &Ctx<'js>, bytes: &[u8]) -> Result<Bytes<'js>> {
    TypedArray::new_copy(ctx.clone(), bytes)
}
