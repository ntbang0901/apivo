//! Mã hóa giá trị bí mật bằng AES-256-GCM trước khi ghi xuống đĩa.

use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use openssl::{
    rand::rand_bytes,
    symm::{Cipher, decrypt_aead, encrypt_aead},
};

use crate::DbError;

const KEY: usize = 32;
const NONCE: usize = 12;
const TAG: usize = 16;

/// Khóa chính của app, chỉ nằm trong bộ nhớ và trong nơi cất khóa.
#[derive(Clone)]
pub struct Key([u8; KEY]);

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(***)")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("không đọc được khóa mã hóa: {0}")]
    Io(#[from] io::Error),
    #[error("khóa mã hóa đã lưu bị hỏng")]
    Damaged,
    #[error("chưa mở khóa phần bí mật: {0}")]
    Locked(String),
}

/// Nơi cất khóa chính, ví dụ Keychain của macOS.
pub trait KeySource: Send + Sync {
    /// Đọc khóa, chưa có thì tạo mới.
    fn key(&self) -> Result<Key, KeyError>;
}

/// Khóa đã có sẵn trong bộ nhớ.
impl KeySource for Key {
    fn key(&self) -> Result<Key, KeyError> {
        Ok(self.clone())
    }
}

impl Key {
    pub fn random() -> Result<Self, KeyError> {
        let mut key = [0; KEY];
        rand_bytes(&mut key).map_err(io::Error::from)?;
        Ok(Self(key))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, KeyError> {
        Ok(Self(bytes.try_into().map_err(|_| KeyError::Damaged)?))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// `place` được gắn vào bản mã, nên chép bản mã sang chỗ khác thì không mở được.
    pub(crate) fn seal(&self, place: &str, text: &str) -> Result<Vec<u8>, DbError> {
        let mut sealed = vec![0; NONCE];
        rand_bytes(&mut sealed).map_err(|_| DbError::Unsealable)?;
        let mut tag = [0; TAG];
        let cipher = Cipher::aes_256_gcm();
        let hidden = encrypt_aead(
            cipher,
            &self.0,
            Some(&sealed),
            place.as_bytes(),
            text.as_bytes(),
            &mut tag,
        )
        .map_err(|_| DbError::Unsealable)?;
        sealed.extend(hidden);
        sealed.extend(tag);
        Ok(sealed)
    }

    pub(crate) fn open(&self, place: &str, sealed: &[u8]) -> Result<String, DbError> {
        let (nonce, rest) = sealed.split_at_checked(NONCE).ok_or(DbError::Unsealable)?;
        let (hidden, tag) = rest.split_last_chunk::<TAG>().ok_or(DbError::Unsealable)?;
        let text = decrypt_aead(
            Cipher::aes_256_gcm(),
            &self.0,
            Some(nonce),
            place.as_bytes(),
            hidden,
            tag,
        )
        .map_err(|_| DbError::Unsealable)?;
        String::from_utf8(text).map_err(|_| DbError::Unsealable)
    }
}

/// Khóa nằm trong một file chỉ chủ máy đọc được. Dùng khi không có nơi cất khóa của hệ điều hành.
pub struct FileKey(pub PathBuf);

impl KeySource for FileKey {
    fn key(&self) -> Result<Key, KeyError> {
        if let Some(key) = self.kept()? {
            return Ok(key);
        }
        // App, lệnh ở terminal và tiến trình nền có thể cùng là người đầu tiên: chỉ một nơi được tạo.
        let turn = private().truncate(false).open(beside(&self.0, "lock"))?;
        turn.lock()?;
        if let Some(key) = self.kept()? {
            return Ok(key);
        }
        let key = Key::random()?;
        // Đổi tên sau khi ghi xong, nên người đọc không bao giờ thấy một khóa viết dở.
        let draft = beside(&self.0, "new");
        let mut file = private().truncate(true).open(&draft)?;
        file.write_all(key.bytes())?;
        file.sync_all()?;
        fs::rename(&draft, &self.0)?;
        Ok(key)
    }
}

impl FileKey {
    /// `None` khi chưa có file khóa.
    fn kept(&self) -> Result<Option<Key>, KeyError> {
        let mut bytes = vec![];
        match File::open(&self.0) {
            Ok(mut file) => file.read_to_end(&mut bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        Key::from_bytes(&bytes).map(Some)
    }
}

/// File chỉ chủ máy đọc được.
fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(ending);
    name.into()
}
