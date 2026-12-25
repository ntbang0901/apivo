use std::collections::BTreeMap;

use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::{Db, DbError};

/// Trạng thái giao diện và cài đặt. `workspace` trống là của cả app.
impl Db {
    pub fn state(&self, workspace: &str, key: &str) -> Result<Option<Value>, DbError> {
        let text: Option<String> = self
            .lock()
            .prepare_cached("SELECT value FROM state WHERE workspace = ?1 AND key = ?2")?
            .query_row([workspace, key], |row| row.get(0))
            .optional()?;
        Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
    }

    pub fn states(&self, workspace: &str) -> Result<BTreeMap<String, Value>, DbError> {
        let connection = self.lock();
        let mut query =
            connection.prepare_cached("SELECT key, value FROM state WHERE workspace = ?1")?;
        let rows = query.query_map([workspace], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.map(|row| {
            let (key, value) = row?;
            Ok((key, serde_json::from_str(&value)?))
        })
        .collect()
    }

    /// `None` là xóa, để lần đọc sau nhận giá trị mặc định.
    pub fn set_state(
        &self,
        workspace: &str,
        key: &str,
        value: Option<&Value>,
    ) -> Result<(), DbError> {
        let connection = self.lock();
        match value {
            Some(value) => connection.execute(
                "INSERT INTO state (workspace, key, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (workspace, key) DO UPDATE SET value = ?3",
                params![workspace, key, value.to_string()],
            ),
            None => connection.execute(
                "DELETE FROM state WHERE workspace = ?1 AND key = ?2",
                [workspace, key],
            ),
        }?;
        Ok(())
    }
}
