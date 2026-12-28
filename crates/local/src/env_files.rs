use rusqlite::params;

use crate::{Db, DbError};

/// The `.env` file an environment takes values from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvFile {
    pub environment: String,
    pub path: String,
    /// Stamp of the file at the last read.
    pub stamp: String,
}

impl Db {
    pub fn env_files(&self, workspace: &str) -> Result<Vec<EnvFile>, DbError> {
        let connection = self.lock();
        let mut query = connection
            .prepare_cached("SELECT environment, path, stamp FROM env_file WHERE workspace = ?1")?;
        let rows = query.query_map([workspace], |row| {
            Ok(EnvFile {
                environment: row.get(0)?,
                path: row.get(1)?,
                stamp: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn save_env_file(&self, workspace: &str, file: &EnvFile) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO env_file (workspace, environment, path, stamp) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (workspace, environment) DO UPDATE SET path = ?3, stamp = ?4",
            params![workspace, file.environment, file.path, file.stamp],
        )?;
        Ok(())
    }

    pub fn forget_env_file(&self, workspace: &str, environment: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM env_file WHERE workspace = ?1 AND environment = ?2",
            [workspace, environment],
        )?;
        Ok(())
    }
}
