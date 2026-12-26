//! Dựng khóa từ chữ người dùng gõ.

use icu_normalizer::ComposingNormalizerBorrowed;
use openssl::{base64, pkcs5::scrypt, rand::rand_bytes};
use serde::{Deserialize, Serialize};

use crate::{DbError, Key, KeyError};

/// Chữ số và chữ cái dễ đọc: không có I, L, O, U để khỏi nhầm khi chép tay.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CODE: usize = 32;
const GROUP: usize = 4;
const SALT: usize = 16;

/// Tham số của scrypt, cất cạnh bản mã để về sau tăng lên mà bản cũ vẫn mở được.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Lock {
    n: u64,
    r: u64,
    p: u64,
    salt: String,
}

impl Lock {
    pub fn new() -> Result<Self, DbError> {
        let mut salt = [0; SALT];
        rand_bytes(&mut salt).map_err(|_| DbError::Unsealable)?;
        Ok(Self {
            n: 1 << 17,
            r: 8,
            p: 1,
            salt: base64::encode_block(&salt),
        })
    }

    pub fn key(&self, words: &str) -> Result<Key, DbError> {
        // File người khác đưa có thể đòi vài chục GB bộ nhớ.
        let allowed = self.n.is_power_of_two()
            && (2..=1 << 20).contains(&self.n)
            && (1..=16).contains(&self.r)
            && (1..=4).contains(&self.p);
        if !allowed {
            return Err(KeyError::Damaged.into());
        }
        let salt = base64::decode_block(&self.salt).map_err(|_| KeyError::Damaged)?;
        let mut key = [0; 32];
        let memory = 128 * self.r * (self.n + self.p + 2);
        scrypt(
            words.as_bytes(),
            &salt,
            self.n,
            self.r,
            self.p,
            memory + (1 << 20),
            &mut key,
        )
        .map_err(|_| KeyError::Damaged)?;
        Ok(Key::from_bytes(&key)?)
    }
}

/// Hai bàn phím gõ cùng một chữ có dấu có thể cho hai chuỗi byte khác nhau.
pub(super) fn password(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfkc()
        .normalize(text)
        .into_owned()
}

/// Mã khôi phục như lúc tạo ra, dù người dùng gõ chữ thường, thiếu gạch hay nhầm O với 0.
pub(super) fn recovery_code(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| match letter.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            letter => letter,
        })
        .collect()
}

/// Mã khôi phục mới, 160 bit, chia nhóm bốn chữ.
pub fn new_recovery_code() -> Result<String, DbError> {
    let mut bytes = [0; CODE];
    rand_bytes(&mut bytes).map_err(|_| DbError::Unsealable)?;
    let letters: Vec<u8> = bytes
        .iter()
        .map(|byte| LETTERS[usize::from(byte % 32)])
        .collect();
    let groups: Vec<String> = letters
        .chunks(GROUP)
        .map(|group| group.iter().copied().map(char::from).collect())
        .collect();
    Ok(groups.join("-"))
}

/// Chữ đã mã hóa bằng mật khẩu, để ghi ra file.
#[derive(Serialize, Deserialize)]
struct SealedText {
    kdf: String,
    #[serde(flatten)]
    lock: Lock,
    cipher: String,
    data: String,
}

const KDF: &str = "scrypt";
const CIPHER: &str = "aes-256-gcm";

/// Mã hóa `text` bằng mật khẩu, trả về JSON mang theo mọi thứ cần để mở lại ở máy khác.
pub fn seal_with(words: &str, place: &str, text: &str) -> Result<serde_json::Value, DbError> {
    let lock = Lock::new()?;
    let sealed = lock.key(&password(words))?.seal(place, text)?;
    Ok(serde_json::to_value(SealedText {
        kdf: KDF.into(),
        lock,
        cipher: CIPHER.into(),
        data: base64::encode_block(&sealed),
    })?)
}

/// `Unsealable` là sai mật khẩu hoặc nội dung đã bị sửa: hai chuyện này không phân biệt được.
pub fn open_with(words: &str, place: &str, sealed: &serde_json::Value) -> Result<String, DbError> {
    let sealed: SealedText = serde_json::from_value(sealed.clone())?;
    if sealed.kdf != KDF || sealed.cipher != CIPHER {
        return Err(DbError::Newer);
    }
    let data = base64::decode_block(&sealed.data).map_err(|_| KeyError::Damaged)?;
    sealed.lock.key(&password(words))?.open(place, &data)
}
