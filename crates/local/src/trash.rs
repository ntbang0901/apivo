use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{Db, DbError, now};

/// Một phần tử đang nằm trong thùng rác.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TrashEntry {
    pub id: String,
    pub removed_at: i64,
    pub kind: String,
    pub name: String,
    /// Chỗ cũ và chỗ đang để file, chỉ phần lưu file mới cần đọc.
    #[serde(skip)]
    #[ts(skip)]
    pub origin: Value,
}

const COLUMNS: &str = "id, removed_at, kind, name, origin";

impl Db {
    pub fn add_trash(
        &self,
        workspace: &str,
        id: &str,
        kind: &str,
        name: &str,
        origin: &Value,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT OR REPLACE INTO trash (id, workspace, removed_at, kind, name, origin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, workspace, now(), kind, name, origin.to_string()],
        )?;
        Ok(())
    }

    /// Mới xóa đứng trước.
    pub fn trash(&self, workspace: &str) -> Result<Vec<TrashEntry>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM trash WHERE workspace = ?1 ORDER BY removed_at DESC, rowid DESC"
        ))?;
        let rows = query.query_map([workspace], read)?;
        rows.map(|row| finish(row?)).collect()
    }

    pub fn trash_entry(&self, workspace: &str, id: &str) -> Result<Option<TrashEntry>, DbError> {
        self.lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM trash WHERE workspace = ?1 AND id = ?2"
            ))?
            .query_row([workspace, id], read)
            .optional()?
            .map(finish)
            .transpose()
    }

    pub fn remove_trash(&self, id: &str) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM trash WHERE id = ?1", [id])?;
        Ok(())
    }
}

type Raw = (TrashEntry, String);

fn read(row: &Row<'_>) -> rusqlite::Result<Raw> {
    let entry = TrashEntry {
        id: row.get(0)?,
        removed_at: row.get(1)?,
        kind: row.get(2)?,
        name: row.get(3)?,
        origin: Value::Null,
    };
    Ok((entry, row.get(4)?))
}

fn finish((entry, origin): Raw) -> Result<TrashEntry, DbError> {
    Ok(TrashEntry {
        origin: serde_json::from_str(&origin)?,
        ..entry
    })
}
