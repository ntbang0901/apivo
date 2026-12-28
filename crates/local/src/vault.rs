//! Két bí mật: một kho chung cho mọi workspace trên máy.
//!
//! Mỗi mục được mã hóa bằng một khóa két riêng. Khóa két lại được bọc bằng khóa của app, hoặc bằng mật
//! khẩu và mã khôi phục, nên đổi mật khẩu không phải đụng tới từng mục.

pub(crate) mod grants;
mod items;
mod lock;
mod name;
mod stores;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Db, DbError, Key, KeyError};

pub use grants::VaultGrant;
pub use items::{NewVaultItem, VaultChange, VaultImported, VaultItem, VaultLink};
use lock::Lock;
pub use lock::{new_recovery_code, open_with, seal_with};
pub use name::{check_vault_name, vault_name};
pub use stores::{NewVaultStore, StoreSecret, VaultStore};

const APP: &str = "app";
const PASSWORD: &str = "password";
const RECOVERY: &str = "recovery";

/// Két đang được khóa bằng gì.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VaultKeyState {
    pub password: bool,
    pub recovery: bool,
}

impl Db {
    pub fn vault_key_state(&self) -> Result<VaultKeyState, DbError> {
        let connection = self.lock();
        let has = |kind: &str| {
            connection
                .prepare_cached("SELECT 1 FROM vault_key WHERE kind = ?1")?
                .exists([kind])
        };
        Ok(VaultKeyState {
            password: has(PASSWORD)?,
            recovery: has(RECOVERY)?,
        })
    }

    /// Khóa két khi không đặt mật khẩu, chưa có thì tạo. `None` là phải hỏi mật khẩu.
    pub fn vault_key(&self) -> Result<Option<Key>, DbError> {
        if let Some((sealed, _)) = self.wrapped(APP)? {
            return unwrap(self.key()?, APP, &sealed).map(Some);
        }
        if self.wrapped(PASSWORD)?.is_some() {
            return Ok(None);
        }
        let key = Key::random()?;
        let sealed = wrap(self.key()?, APP, &key)?;
        // Nơi khác vừa tạo trước thì dùng khóa của nơi đó.
        self.lock().execute(
            "INSERT INTO vault_key (kind, sealed) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![APP, sealed],
        )?;
        let (sealed, _) = self.wrapped(APP)?.ok_or(DbError::Unsealable)?;
        unwrap(self.key()?, APP, &sealed).map(Some)
    }

    /// `None` khi mật khẩu sai. Cố ý chậm, nên đừng gọi ở luồng đang phục vụ giao diện.
    pub fn unlock_vault(&self, password: &str) -> Result<Option<Key>, DbError> {
        self.unwrap_with(PASSWORD, &lock::password(password))
    }

    pub fn unlock_vault_with_code(&self, code: &str) -> Result<Option<Key>, DbError> {
        self.unwrap_with(RECOVERY, &lock::recovery_code(code))
    }

    fn unwrap_with(&self, kind: &str, words: &str) -> Result<Option<Key>, DbError> {
        let Some((sealed, Some(lock))) = self.wrapped(kind)? else {
            return Ok(None);
        };
        let lock: Lock = serde_json::from_str(&lock)?;
        match unwrap(&lock.key(words)?, kind, &sealed) {
            Err(DbError::Unsealable) => Ok(None),
            result => result.map(Some),
        }
    }

    /// Đặt hay đổi mật khẩu. Thiếu `code` thì mã khôi phục cũ vẫn dùng được.
    pub fn set_vault_password(
        &self,
        key: &Key,
        password: &str,
        code: Option<&str>,
    ) -> Result<(), DbError> {
        let password = wrap_with(PASSWORD, &lock::password(password), key)?;
        let code = code
            .map(|code| wrap_with(RECOVERY, &lock::recovery_code(code), key))
            .transpose()?;
        {
            let mut connection = self.lock();
            let change = connection.transaction()?;
            put(&change, PASSWORD, &password)?;
            if let Some(code) = &code {
                put(&change, RECOVERY, code)?;
            }
            change.execute("DELETE FROM vault_key WHERE kind = ?1", [APP])?;
            change.commit()?;
        }
        // Bản bọc bằng khóa của app mà còn trong nhật ký ghi thì mật khẩu không chặn được ai.
        self.flush()
    }

    pub fn set_vault_recovery(&self, key: &Key, code: &str) -> Result<(), DbError> {
        let wrapped = wrap_with(RECOVERY, &lock::recovery_code(code), key)?;
        put(&self.lock(), RECOVERY, &wrapped)?;
        self.flush()
    }

    /// Bỏ mật khẩu: két lại tự mở.
    pub fn clear_vault_password(&self, key: &Key) -> Result<(), DbError> {
        let sealed = wrap(self.key()?, APP, key)?;
        let mut connection = self.lock();
        let change = connection.transaction()?;
        put(&change, APP, &(sealed, None))?;
        change.execute("DELETE FROM vault_key WHERE kind != ?1", [APP])?;
        change.commit()?;
        Ok(())
    }

    /// Bỏ khóa và mọi giá trị, giữ lại tên, ghi chú và tên miền để người dùng nhập lại. Kết nối tới kho
    /// ngoài và liên kết cũng ở lại, còn khóa đăng nhập và phiên thì không.
    pub fn reset_vault(&self) -> Result<(), DbError> {
        {
            let mut connection = self.lock();
            let change = connection.transaction()?;
            change.execute("DELETE FROM vault_key", [])?;
            change.execute("DELETE FROM vault_item WHERE removed_at IS NOT NULL", [])?;
            change.execute("DELETE FROM vault_store WHERE removed_at IS NOT NULL", [])?;
            change.execute("UPDATE vault_item SET sealed = NULL", [])?;
            change.execute("UPDATE vault_store SET sealed = NULL, session = NULL", [])?;
            change.commit()?;
        }
        self.flush()
    }

    fn wrapped(&self, kind: &str) -> Result<Option<Wrapped>, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT sealed, lock FROM vault_key WHERE kind = ?1")?
            .query_row([kind], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?)
    }
}

/// Bản mã của khóa két, và cách dựng khóa mở nó khi khóa đó là chữ người dùng gõ.
type Wrapped = (Vec<u8>, Option<String>);

fn put(connection: &Connection, kind: &str, (sealed, lock): &Wrapped) -> Result<(), DbError> {
    connection.execute(
        "INSERT INTO vault_key (kind, sealed, lock) VALUES (?1, ?2, ?3)
         ON CONFLICT (kind) DO UPDATE SET sealed = ?2, lock = ?3",
        params![kind, sealed, lock],
    )?;
    Ok(())
}

fn wrap_with(kind: &str, words: &str, key: &Key) -> Result<Wrapped, DbError> {
    let lock = Lock::new()?;
    let sealed = wrap(&lock.key(words)?, kind, key)?;
    Ok((sealed, Some(serde_json::to_string(&lock)?)))
}

fn wrap(outer: &Key, kind: &str, key: &Key) -> Result<Vec<u8>, DbError> {
    outer.seal(&place(kind), &openssl::base64::encode_block(key.bytes()))
}

fn unwrap(outer: &Key, kind: &str, sealed: &[u8]) -> Result<Key, DbError> {
    let text = outer.open(&place(kind), sealed)?;
    let bytes = openssl::base64::decode_block(&text).map_err(|_| KeyError::Damaged)?;
    Ok(Key::from_bytes(&bytes)?)
}

fn place(kind: &str) -> String {
    format!("vault key\n{kind}")
}
