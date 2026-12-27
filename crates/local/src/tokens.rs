use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::Value;

use crate::{Db, DbError, Key, SecretInfo, now};

/// Một token trong danh sách, không kèm giá trị.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenRow {
    pub id: String,
    /// Dấu vân tay của cách lấy token này.
    pub config: String,
    /// Đang được dùng cho `config`.
    pub active: bool,
    pub updated_at: i64,
    /// Phần đọc được, do nơi gọi quyết định có gì.
    pub info: Value,
}

const COLUMNS: &str = "id, config, active, updated_at, info";

pub(crate) fn owner(workspace: &str) -> String {
    format!("tokens/{workspace}")
}

impl Db {
    /// Ghi token và chọn luôn nó cho `config`. `id` đã có thì thay giá trị cũ.
    pub fn put_token(
        &self,
        key: &Key,
        workspace: &str,
        (id, config): (&str, &str),
        info: &Value,
        value: &str,
    ) -> Result<(), DbError> {
        // Giá trị vào trước: đứt giữa chừng thì thừa một giá trị không ai thấy, chứ không có dòng rỗng.
        self.put_secret(key, &owner(workspace), id, value, &SecretInfo::default())?;
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute(
            "INSERT INTO token (id, workspace, config, active, updated_at, info)
             VALUES (?1, ?2, ?3, 1, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET config = ?3, active = 1, updated_at = ?4, info = ?5",
            params![id, workspace, config, now(), info.to_string()],
        )?;
        choose(&change, workspace, id)?;
        change.commit()?;
        Ok(())
    }

    /// Thay giá trị của một token mà không đổi token đang dùng. `false` khi nó đã bị xóa.
    pub fn renew_token(
        &self,
        key: &Key,
        workspace: &str,
        id: &str,
        info: &Value,
        value: &str,
    ) -> Result<bool, DbError> {
        if self.token(workspace, id)?.is_none() {
            return Ok(false);
        }
        self.put_secret(key, &owner(workspace), id, value, &SecretInfo::default())?;
        let renewed = self.lock().execute(
            "UPDATE token SET updated_at = ?3, info = ?4 WHERE workspace = ?1 AND id = ?2",
            params![workspace, id, now(), info.to_string()],
        )?;
        if renewed == 0 {
            // Bị xóa ngay lúc đang ghi thì không để giá trị nằm lại.
            self.remove_token(workspace, id)?;
        }
        Ok(renewed > 0)
    }

    /// Mới lấy đứng trước.
    pub fn tokens(&self, workspace: &str) -> Result<Vec<TokenRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM token WHERE workspace = ?1 ORDER BY updated_at DESC, rowid DESC"
        ))?;
        let rows = query.query_map([workspace], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn token(&self, workspace: &str, id: &str) -> Result<Option<TokenRow>, DbError> {
        Ok(self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM token WHERE workspace = ?1 AND id = ?2"
            ))?
            .query_row([workspace, id], read)
            .optional()?)
    }

    pub fn active_token(&self, workspace: &str, config: &str) -> Result<Option<TokenRow>, DbError> {
        Ok(self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM token WHERE workspace = ?1 AND config = ?2 AND active = 1"
            ))?
            .query_row([workspace, config], read)
            .optional()?)
    }

    pub fn token_value(
        &self,
        key: &Key,
        workspace: &str,
        id: &str,
    ) -> Result<Option<String>, DbError> {
        self.secret(key, &owner(workspace), id)
    }

    /// Dùng token này cho mọi request có cùng cách lấy.
    pub fn use_token(&self, workspace: &str, id: &str) -> Result<(), DbError> {
        choose(&self.lock(), workspace, id)
    }

    /// Xóa cái đang dùng thì cái mới nhất cùng cách lấy được dùng thay.
    pub fn remove_token(&self, workspace: &str, id: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute(
            "DELETE FROM secret WHERE owner = ?1 AND name = ?2",
            [&owner(workspace), id],
        )?;
        let removed: Option<(String, bool)> = change
            .query_row(
                "DELETE FROM token WHERE workspace = ?1 AND id = ?2 RETURNING config, active",
                [workspace, id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((config, true)) = removed {
            let next: Option<String> = change
                .query_row(
                    "SELECT id FROM token WHERE workspace = ?1 AND config = ?2
                     ORDER BY updated_at DESC, rowid DESC LIMIT 1",
                    [workspace, &config],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(next) = next {
                choose(&change, workspace, &next)?;
            }
        }
        change.commit()?;
        Ok(())
    }
}

fn choose(connection: &Connection, workspace: &str, id: &str) -> Result<(), DbError> {
    connection.execute(
        "UPDATE token SET active = (id = ?2) WHERE workspace = ?1
         AND config = (SELECT config FROM token WHERE workspace = ?1 AND id = ?2)",
        [workspace, id],
    )?;
    Ok(())
}

/// Dùng token này khi cách lấy của nó chưa có token nào được dùng.
pub(crate) fn use_if_none(
    connection: &Connection,
    workspace: &str,
    id: &str,
) -> Result<(), DbError> {
    let used: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM token WHERE workspace = ?1 AND active
         AND config = (SELECT config FROM token WHERE workspace = ?1 AND id = ?2))",
        [workspace, id],
        |row| row.get(0),
    )?;
    if used {
        return Ok(());
    }
    choose(connection, workspace, id)
}

fn read(row: &Row<'_>) -> rusqlite::Result<TokenRow> {
    let info: String = row.get(4)?;
    Ok(TokenRow {
        id: row.get(0)?,
        config: row.get(1)?,
        active: row.get(2)?,
        updated_at: row.get(3)?,
        // Hỏng thì vẫn phải hiện để người dùng xóa được.
        info: serde_json::from_str(&info).unwrap_or_default(),
    })
}
