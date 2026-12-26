use std::collections::BTreeMap;

use rusqlite::{OptionalExtension, Row, params};
use serde_json::Value;

use crate::{Db, DbError};

/// Một dòng như đang nằm trên đĩa: chữ thường của bản app cũ, bản mã, hoặc không có gì.
type Stored = (Option<String>, Option<Vec<u8>>);

fn stored(row: &Row<'_>, from: usize) -> rusqlite::Result<Stored> {
    Ok((row.get(from)?, row.get(from + 1)?))
}

/// Giá trị riêng của máy này cho các biến không phải bí mật. Vẫn được mã hóa trên đĩa, vì người dùng
/// hay để token trong biến thường.
impl Db {
    /// `None` là script đã xóa biến đó.
    pub fn local_values(
        &self,
        workspace: &str,
        scope: &str,
    ) -> Result<BTreeMap<String, Option<Value>>, DbError> {
        let rows: Vec<(String, Stored)> = {
            let connection = self.lock();
            let mut query = connection.prepare_cached(
                "SELECT name, value, sealed FROM local_value WHERE workspace = ?1 AND scope = ?2",
            )?;
            let rows = query.query_map([workspace, scope], |row| {
                Ok((row.get::<_, String>(0)?, stored(row, 1)?))
            })?;
            rows.collect::<Result<_, _>>()?
        };
        rows.into_iter()
            .map(|(name, stored)| {
                let value = self.open_value(&place(workspace, scope, &name), stored)?;
                Ok((name, value))
            })
            .collect()
    }

    /// Giá trị của một biến, đủ để hỏi từng biến mà không đọc lại cả nhóm.
    pub fn local_value(
        &self,
        workspace: &str,
        scope: &str,
        name: &str,
    ) -> Result<Option<Option<Value>>, DbError> {
        let row = self
            .lock()
            .prepare_cached(
                "SELECT value, sealed FROM local_value
                 WHERE workspace = ?1 AND scope = ?2 AND name = ?3",
            )?
            .query_row([workspace, scope, name], |row| stored(row, 0))
            .optional()?;
        row.map(|row| self.open_value(&place(workspace, scope, name), row))
            .transpose()
    }

    fn open_value(&self, place: &str, (plain, sealed): Stored) -> Result<Option<Value>, DbError> {
        let text = match sealed {
            Some(sealed) => Some(self.key()?.open(place, &sealed)?),
            None => plain,
        };
        Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
    }

    /// `None` ghi nhận là biến đã bị xóa trên máy này.
    pub fn set_local_value(
        &self,
        workspace: &str,
        scope: &str,
        name: &str,
        value: Option<&Value>,
    ) -> Result<(), DbError> {
        let sealed = value
            .map(|value| {
                self.key()?
                    .seal(&place(workspace, scope, name), &value.to_string())
            })
            .transpose()?;
        self.lock().execute(
            "INSERT INTO local_value (workspace, scope, name, sealed) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (workspace, scope, name) DO UPDATE SET value = NULL, sealed = ?4",
            params![workspace, scope, name, sealed],
        )?;
        Ok(())
    }

    /// Mã hóa những giá trị bản app cũ để ở dạng chữ. Chưa lấy được khóa thì để nguyên cho lần sau, vì
    /// chữ vẫn đọc được còn hơn không mở được app.
    pub(crate) fn seal_old_values(&self) -> Result<(), DbError> {
        let old: Vec<[String; 4]> = {
            let connection = self.lock();
            let mut query = connection.prepare(
                "SELECT workspace, scope, name, value FROM local_value WHERE value IS NOT NULL",
            )?;
            let rows = query.query_map([], |row| {
                Ok([row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?])
            })?;
            rows.collect::<Result<_, _>>()?
        };
        if old.is_empty() {
            return Ok(());
        }
        let Ok(key) = self.key() else { return Ok(()) };
        {
            let mut connection = self.lock();
            let change = connection.transaction()?;
            for [workspace, scope, name, text] in &old {
                let sealed = key.seal(&place(workspace, scope, name), text)?;
                change.execute(
                    "UPDATE local_value SET value = NULL, sealed = ?4
                     WHERE workspace = ?1 AND scope = ?2 AND name = ?3",
                    params![workspace, scope, name, sealed],
                )?;
            }
            change.commit()?;
        }
        self.flush()
    }

    /// Bỏ mọi giá trị riêng của một scope đã bị xóa hẳn.
    pub fn forget_scope(&self, workspace: &str, scope: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM local_value WHERE workspace = ?1 AND scope = ?2",
            [workspace, scope],
        )?;
        Ok(())
    }

    /// Quay về dùng giá trị chung trong file.
    pub fn forget_local_value(
        &self,
        workspace: &str,
        scope: &str,
        name: &str,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM local_value WHERE workspace = ?1 AND scope = ?2 AND name = ?3",
            [workspace, scope, name],
        )?;
        Ok(())
    }
}

fn place(workspace: &str, scope: &str, name: &str) -> String {
    format!("value\n{workspace}\n{scope}\n{name}")
}
