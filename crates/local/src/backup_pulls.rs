//! Which servers this machine keeps a daily copy of. The key for each is only stored encrypted.

use rusqlite::{OptionalExtension, Row, params};

use crate::{Db, DbError, Key};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupPull {
    pub remote: String,
    pub folder: String,
    /// How many copies to keep in the folder.
    pub keep: u32,
    pub key_id: String,
    /// Names of the files written into the folder, oldest first. Nothing else there is removed.
    pub files: Vec<String>,
    pub tried_at: Option<i64>,
    pub done_at: Option<i64>,
    pub error: Option<String>,
    pub stopped: bool,
}

fn place(remote: &str) -> String {
    format!("backup/{remote}")
}

const SELECT: &str = "SELECT remote, folder, keep, key_id, files, tried_at, done_at, error, stopped
    FROM backup_pull";

fn pull(row: &Row) -> rusqlite::Result<BackupPull> {
    let files: String = row.get(4)?;
    Ok(BackupPull {
        remote: row.get(0)?,
        folder: row.get(1)?,
        keep: row.get(2)?,
        key_id: row.get(3)?,
        files: serde_json::from_str(&files).unwrap_or_default(),
        tried_at: row.get(5)?,
        done_at: row.get(6)?,
        error: row.get(7)?,
        stopped: row.get(8)?,
    })
}

impl Db {
    pub fn backup_pulls(&self) -> Result<Vec<BackupPull>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!("{SELECT} ORDER BY remote"))?;
        let rows = query.query_map([], pull)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn backup_pull(&self, remote: &str) -> Result<Option<BackupPull>, DbError> {
        let sql = format!("{SELECT} WHERE remote = ?1");
        Ok(self.lock().query_row(&sql, [remote], pull).optional()?)
    }

    /// Starts keeping copies of a server, forgetting how an earlier try went.
    pub fn start_backup_pull(
        &self,
        key: &Key,
        pull: &BackupPull,
        token: &str,
    ) -> Result<(), DbError> {
        let sealed = key.seal(&place(&pull.remote), token)?;
        let files = serde_json::to_string(&pull.files).unwrap_or_default();
        self.lock().execute(
            "INSERT OR REPLACE INTO backup_pull
                (remote, folder, keep, key_id, sealed, files, tried_at, done_at, error, stopped)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, NULL, 0)",
            params![
                pull.remote,
                pull.folder,
                pull.keep,
                pull.key_id,
                sealed,
                files,
                pull.done_at
            ],
        )?;
        Ok(())
    }

    /// Another folder or another count, with the same key.
    pub fn change_backup_pull(&self, pull: &BackupPull) -> Result<(), DbError> {
        let files = serde_json::to_string(&pull.files).unwrap_or_default();
        self.lock().execute(
            "UPDATE backup_pull
             SET folder = ?2, keep = ?3, files = ?4, done_at = ?5, tried_at = NULL, error = NULL
             WHERE remote = ?1",
            params![pull.remote, pull.folder, pull.keep, files, pull.done_at],
        )?;
        Ok(())
    }

    /// How the last try went. The settings and the key stay as they are; a try that ends after the
    /// folder was changed or the copies were stopped says nothing.
    pub fn record_backup_pull(&self, pull: &BackupPull) -> Result<(), DbError> {
        let files = serde_json::to_string(&pull.files).unwrap_or_default();
        self.lock().execute(
            "UPDATE backup_pull
             SET files = ?2, tried_at = ?3, done_at = ?4, error = ?5, stopped = ?6
             WHERE remote = ?1 AND key_id = ?7 AND folder = ?8 AND stopped = 0",
            params![
                pull.remote,
                files,
                pull.tried_at,
                pull.done_at,
                pull.error,
                pull.stopped,
                pull.key_id,
                pull.folder
            ],
        )?;
        Ok(())
    }

    pub fn backup_token(&self, key: &Key, remote: &str) -> Result<Option<String>, DbError> {
        let sealed: Option<Vec<u8>> = self
            .lock()
            .query_row(
                "SELECT sealed FROM backup_pull WHERE remote = ?1",
                [remote],
                |row| row.get(0),
            )
            .optional()?;
        sealed
            .map(|sealed| key.open(&place(remote), &sealed))
            .transpose()
    }

    pub fn remove_backup_pull(&self, remote: &str) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM backup_pull WHERE remote = ?1", [remote])?;
        Ok(())
    }
}
