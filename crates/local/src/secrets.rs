use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Db, DbError, Key, now};

/// Thông tin đi kèm một giá trị bí mật, để dạng chữ vì bản thân nó không bí mật.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SecretInfo {
    pub note: String,
    /// Chỉ được gửi tới các địa chỉ này. Trống là gửi đi đâu cũng được.
    pub domains: Vec<String>,
}

/// Một giá trị bí mật trong danh sách. Không kèm giá trị.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SecretRow {
    pub name: String,
    pub info: SecretInfo,
    pub updated_at: i64,
}

impl Db {
    pub fn put_secret(
        &self,
        key: &Key,
        owner: &str,
        name: &str,
        value: &str,
        info: &SecretInfo,
    ) -> Result<(), DbError> {
        let sealed = key.seal(&place(owner, name), value)?;
        self.lock().execute(
            "INSERT INTO secret (owner, name, sealed, info, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (owner, name) DO UPDATE SET sealed = ?3, info = ?4, updated_at = ?5",
            params![owner, name, sealed, serde_json::to_string(info)?, now()],
        )?;
        Ok(())
    }

    pub fn secret(&self, key: &Key, owner: &str, name: &str) -> Result<Option<String>, DbError> {
        let sealed: Option<Vec<u8>> = self
            .lock()
            .prepare_cached("SELECT sealed FROM secret WHERE owner = ?1 AND name = ?2")?
            .query_row([owner, name], |row| row.get(0))
            .optional()?;
        sealed
            .map(|sealed| key.open(&place(owner, name), &sealed))
            .transpose()
    }

    /// Có giá trị hay không, hỏi được mà không cần khóa.
    pub fn has_secret(&self, owner: &str, name: &str) -> Result<bool, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT 1 FROM secret WHERE owner = ?1 AND name = ?2")?
            .exists([owner, name])?)
    }

    /// Theo thứ tự tên.
    pub fn secrets(&self, owner: &str) -> Result<Vec<SecretRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT name, info, updated_at FROM secret WHERE owner = ?1 ORDER BY name",
        )?;
        let rows = query.query_map([owner], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        rows.map(|row| {
            let (name, info, updated_at) = row?;
            Ok(SecretRow {
                name,
                info: serde_json::from_str(&info)?,
                updated_at,
            })
        })
        .collect()
    }

    pub fn remove_secret(&self, owner: &str, name: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM secret WHERE owner = ?1 AND name = ?2",
            [owner, name],
        )?;
        Ok(())
    }

    /// Mọi giá trị đã chép từ két cho monitor, theo cặp nơi giữ và tên.
    pub fn monitor_copies(&self) -> Result<Vec<(String, String)>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            // '0' đứng ngay sau '/', nên đây là mọi nơi giữ bắt đầu bằng "monitor/".
            "SELECT owner, name FROM secret WHERE owner >= 'monitor/' AND owner < 'monitor0'",
        )?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Bỏ mọi giá trị bí mật của một nơi dùng.
    pub fn remove_secrets(&self, owner: &str) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM secret WHERE owner = ?1", [owner])?;
        Ok(())
    }
}

pub(crate) fn place(owner: &str, name: &str) -> String {
    format!("{owner}\n{name}")
}
