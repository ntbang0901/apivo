use openssl::rand::rand_bytes;

use crate::OAuthError;

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Chữ ngẫu nhiên dùng được trong URL, mỗi ký tự mang 6 bit.
pub fn random_text(length: usize) -> Result<String, OAuthError> {
    let mut bytes = vec![0; length];
    rand_bytes(&mut bytes).map_err(|error| {
        OAuthError::Invalid(format!("máy không tạo được số ngẫu nhiên: {error}"))
    })?;
    let letter = |byte: u8| char::from(LETTERS[usize::from(byte % 64)]);
    Ok(bytes.into_iter().map(letter).collect())
}
