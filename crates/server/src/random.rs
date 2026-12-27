//! Số ngẫu nhiên của OpenSSL, dùng cho mã, token và muối.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};

use crate::door::error::Trouble;

pub fn bytes<const N: usize>() -> Result<[u8; N], Trouble> {
    let mut bytes = [0; N];
    openssl::rand::rand_bytes(&mut bytes)?;
    Ok(bytes)
}

pub fn hex_id<const N: usize>() -> Result<String, Trouble> {
    Ok(hex(&bytes::<N>()?))
}

/// 32 byte ngẫu nhiên dạng base64url, đứng sau tiền tố cho biết loại.
pub fn token(prefix: &str) -> Result<String, Trouble> {
    Ok(format!(
        "{prefix}{}",
        URL_SAFE_NO_PAD.encode(bytes::<32>()?)
    ))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
