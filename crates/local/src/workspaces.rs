use rusqlite::params;
use serde::Serialize;
use ts_rs::TS;

use crate::{Db, DbError, now};

/// Một workspace đã từng mở trên máy này.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecentWorkspace {
    pub id: String,
    pub path: String,
    pub name: String,
    pub opened_at: i64,
}

impl Db {
    pub fn remember_workspace(&self, id: &str, path: &str, name: &str) -> Result<(), DbError> {
        // Hai bản sao của một thư mục có cùng ID; bản mở sau cùng được nhớ.
        self.lock().execute(
            "INSERT INTO workspace (id, path, name, opened_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET path = ?2, name = ?3, opened_at = ?4",
            params![id, path, name, now()],
        )?;
        Ok(())
    }

    /// Mới mở đứng trước.
    pub fn recent_workspaces(&self) -> Result<Vec<RecentWorkspace>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT id, path, name, opened_at FROM workspace ORDER BY opened_at DESC, rowid DESC",
        )?;
        let rows = query.query_map([], |row| {
            Ok(RecentWorkspace {
                id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
                opened_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Bỏ khỏi danh sách đã mở. Thư mục của người dùng không bị đụng tới.
    pub fn forget_workspace(&self, id: &str) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM workspace WHERE id = ?1", [id])?;
        Ok(())
    }
}
