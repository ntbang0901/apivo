use std::io::Read;

use base64::{Engine, prelude::BASE64_STANDARD};
use openssl::{
    error::ErrorStack,
    hash::{Hasher, MessageDigest, hash as digest},
    pkey::PKey,
    sign::Signer,
};
use s1post_core::{Body, Part};

use crate::{AuthError, SignContext};

impl From<ErrorStack> for AuthError {
    fn from(error: ErrorStack) -> Self {
        AuthError::Invalid(format!("OpenSSL báo lỗi khi ký: {error}"))
    }
}

pub fn hash(kind: MessageDigest, data: &[u8]) -> Result<Vec<u8>, AuthError> {
    Ok(digest(kind, data)?.to_vec())
}

/// Băm `before`, tối đa `limit` byte của body, rồi `after`. File được đọc từng đoạn.
pub fn hash_body(
    kind: MessageDigest,
    body: &Body,
    limit: Option<u64>,
    before: &[u8],
    after: &[u8],
) -> Result<Vec<u8>, AuthError> {
    let mut hasher = Hasher::new(kind)?;
    hasher.update(before)?;
    let mut left = limit.unwrap_or(u64::MAX);
    for part in body.parts() {
        match part {
            Part::Bytes(bytes) => {
                let take = left.min(bytes.len() as u64);
                hasher.update(&bytes[..take as usize])?;
                left -= take;
            }
            Part::File { path, .. } => {
                let mut file = std::fs::File::open(path)?.take(left);
                let mut buffer = vec![0; 64 * 1024];
                loop {
                    let count = file.read(&mut buffer)?;
                    if count == 0 {
                        break;
                    }
                    hasher.update(&buffer[..count])?;
                    left -= count as u64;
                }
            }
        }
    }
    hasher.update(after)?;
    Ok(hasher.finish()?.to_vec())
}

pub fn hmac(kind: MessageDigest, key: &[u8], data: &[u8]) -> Result<Vec<u8>, AuthError> {
    // OpenSSL không nhận khóa rỗng. HMAC đệm khóa bằng số 0 nên một byte 0 cho cùng kết quả.
    let key = PKey::hmac(if key.is_empty() { &[0] } else { key })?;
    Ok(Signer::new(kind, &key)?.sign_oneshot_to_vec(data)?)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn base64(bytes: impl AsRef<[u8]>) -> String {
    BASE64_STANDARD.encode(bytes)
}

/// Đọc base64 như Node: nhận cả dạng dùng cho URL, bỏ ký tự lạ, dừng ở dấu `=` đầu tiên.
pub fn base64_lenient(text: &str) -> Vec<u8> {
    let mut bytes = vec![];
    let (mut bits, mut count) = (0u32, 0);
    for letter in text.bytes().take_while(|letter| *letter != b'=') {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    bytes
}

/// UUID v4 lấy từ nguồn ngẫu nhiên của người gọi.
pub fn uuid(context: &SignContext<'_>) -> Result<String, AuthError> {
    let mut bytes = hash(MessageDigest::sha256(), (context.nonce)(32).as_bytes())?;
    bytes.truncate(16);
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let text = hex(&bytes);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &text[..8],
        &text[8..12],
        &text[12..16],
        &text[16..20],
        &text[20..]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_files_and_bytes_as_one_body_up_to_the_limit() {
        let path = std::env::temp_dir().join(format!("s1post-auth-hash-{}", std::process::id()));
        std::fs::write(&path, vec![b'x'; 70_000]).unwrap();
        let mut body = Body::from("ab");
        body.push_file(&path).unwrap();
        body.push_bytes("cd");
        let sha256 = MessageDigest::sha256();
        let whole = [b"<ab".to_vec(), vec![b'x'; 70_000], b"cd>".to_vec()].concat();
        assert_eq!(
            hash_body(sha256, &body, None, b"<", b">").unwrap(),
            hash(sha256, &whole).unwrap()
        );
        assert_eq!(
            hash_body(sha256, &body, Some(66_000), b"", b"").unwrap(),
            hash(sha256, &whole[1..66_001]).unwrap()
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn uuid_has_version_4_shape() {
        let context = SignContext {
            now: std::time::SystemTime::UNIX_EPOCH,
            nonce: &|length| "a".repeat(length),
        };
        let uuid = uuid(&context).unwrap();
        let groups: Vec<usize> = uuid.split('-').map(str::len).collect();
        assert_eq!(groups, [8, 4, 4, 4, 12]);
        assert_eq!(&uuid[14..15], "4");
        assert!(uuid[19..20].starts_with(['8', '9', 'a', 'b']));
    }
}
