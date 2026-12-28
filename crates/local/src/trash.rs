use rusqlite::{OptionalExtension, Row, params};
use serde_json::Value;

use crate::{Db, DbError};

/// One item in the trash.
#[derive(Clone, Debug, PartialEq)]
pub struct TrashEntry {
    pub id: String,
    pub workspace: String,
    pub removed_at: i64,
    pub kind: String,
    pub name: String,
    /// Where it was and where the file is now; only the file storage reads this.
    pub origin: Value,
}

const COLUMNS: &str = "id, workspace, removed_at, kind, name, origin";

impl Db {
    pub fn add_trash(&self, entry: &TrashEntry) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT OR REPLACE INTO trash (id, workspace, removed_at, kind, name, origin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                entry.id,
                entry.workspace,
                entry.removed_at,
                entry.kind,
                entry.name,
                entry.origin.to_string()
            ],
        )?;
        Ok(())
    }

    /// Across workspaces, latest deletion first.
    pub fn trash(&self) -> Result<Vec<TrashEntry>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM trash ORDER BY removed_at DESC, rowid DESC"
        ))?;
        let rows = query.query_map([], read)?;
        rows.map(|row| finish(row?)).collect()
    }

    pub fn trash_entry(&self, id: &str) -> Result<Option<TrashEntry>, DbError> {
        self.lock()
            .prepare_cached(&format!("SELECT {COLUMNS} FROM trash WHERE id = ?1"))?
            .query_row([id], read)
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
        workspace: row.get(1)?,
        removed_at: row.get(2)?,
        kind: row.get(3)?,
        name: row.get(4)?,
        origin: Value::Null,
    };
    Ok((entry, row.get(5)?))
}

fn finish((entry, origin): Raw) -> Result<TrashEntry, DbError> {
    Ok(TrashEntry {
        origin: serde_json::from_str(&origin)?,
        ..entry
    })
}
