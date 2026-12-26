use std::collections::BTreeMap;

use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::{Db, DbError};

/// Giá trị riêng của máy này cho các biến không phải bí mật.
impl Db {
    /// `None` là script đã xóa biến đó.
    pub fn local_values(
        &self,
        workspace: &str,
        scope: &str,
    ) -> Result<BTreeMap<String, Option<Value>>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT name, value FROM local_value WHERE workspace = ?1 AND scope = ?2",
        )?;
        let rows = query.query_map([workspace, scope], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })?;
        rows.map(|row| {
            let (name, value) = row?;
            let value = value.map(|text| serde_json::from_str(&text)).transpose()?;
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
        let value: Option<Option<String>> = self
            .lock()
            .prepare_cached(
                "SELECT value FROM local_value WHERE workspace = ?1 AND scope = ?2 AND name = ?3",
            )?
            .query_row([workspace, scope, name], |row| row.get(0))
            .optional()?;
        let parse = |text: Option<String>| text.map(|text| serde_json::from_str(&text)).transpose();
        Ok(value.map(parse).transpose()?)
    }

    /// `None` ghi nhận là biến đã bị xóa trên máy này.
    pub fn set_local_value(
        &self,
        workspace: &str,
        scope: &str,
        name: &str,
        value: Option<&Value>,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO local_value (workspace, scope, name, value) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (workspace, scope, name) DO UPDATE SET value = ?4",
            params![workspace, scope, name, value.map(Value::to_string)],
        )?;
        Ok(())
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
