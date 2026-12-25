use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::{Db, DbError};

impl Db {
    pub fn cookies(&self, workspace: &str) -> Result<Option<String>, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT cookies FROM cookie_jar WHERE workspace = ?1")?
            .query_row([workspace], |row| row.get(0))
            .optional()?)
    }

    pub fn save_cookies(&self, workspace: &str, cookies: &Value) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO cookie_jar (workspace, cookies) VALUES (?1, ?2)
             ON CONFLICT (workspace) DO UPDATE SET cookies = ?2",
            params![workspace, cookies.to_string()],
        )?;
        Ok(())
    }
}
