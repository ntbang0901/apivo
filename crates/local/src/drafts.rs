use std::collections::BTreeMap;

use rusqlite::params;
use serde_json::Value;

use crate::{Db, DbError, now};

/// Nội dung đang sửa dở của từng tab.
impl Db {
    pub fn drafts(&self, workspace: &str) -> Result<BTreeMap<String, Value>, DbError> {
        let connection = self.lock();
        let mut query =
            connection.prepare_cached("SELECT id, draft FROM draft WHERE workspace = ?1")?;
        let rows = query.query_map([workspace], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.map(|row| {
            let (id, draft) = row?;
            Ok((id, serde_json::from_str(&draft)?))
        })
        .collect()
    }

    pub fn save_draft(&self, workspace: &str, id: &str, draft: &Value) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO draft (workspace, id, draft, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (workspace, id) DO UPDATE SET draft = ?3, updated_at = ?4",
            params![workspace, id, draft.to_string(), now()],
        )?;
        Ok(())
    }

    pub fn remove_draft(&self, workspace: &str, id: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM draft WHERE workspace = ?1 AND id = ?2",
            [workspace, id],
        )?;
        Ok(())
    }
}
