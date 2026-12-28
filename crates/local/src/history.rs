mod search;

use rusqlite::{OptionalExtension, Row, params, params_from_iter};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{Db, DbError, Key, now};

pub(crate) use search::fold_old_rows;
pub use search::{HistoryFilter, HistoryOutcome, fold};

/// One send, enough for one history row.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub at: i64,
    /// ID of the saved request, or of the draft for a send from an unsaved tab.
    pub item: Option<String>,
    pub name: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    /// Milliseconds.
    pub elapsed: Option<f64>,
    /// Body bytes after decompression.
    pub size: Option<i64>,
    pub error: Option<String>,
    /// `send` when the user sent it, `run` for a collection run.
    pub source: String,
    /// Pinned by the user, so age cleanup keeps it.
    pub kept: bool,
}

/// The whole request as sent and its result, to open it again.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryDetail {
    pub entry: HistoryEntry,
    pub parent: Option<String>,
    /// May be partly redacted, see [`Db::exact_history_request`].
    pub request: Value,
    pub report: Value,
    /// The intact copy of `request` is in the encrypted part.
    pub sealed: bool,
}

/// Disk space history takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryUsage {
    pub count: i64,
    pub kept: i64,
    pub bytes: i64,
}

#[derive(Clone, Debug, Default)]
pub struct NewHistory {
    pub at: i64,
    pub item: Option<String>,
    pub parent: Option<String>,
    pub name: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub elapsed: Option<f64>,
    pub size: Option<i64>,
    pub error: Option<String>,
    pub source: String,
    pub request: Value,
    pub report: Value,
    pub body: Vec<u8>,
}

/// One sent address, merging all identical sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentAddress {
    pub method: String,
    pub url: String,
    pub item: Option<String>,
    /// ID of the latest send.
    pub last: i64,
    pub at: i64,
    pub times: u32,
}

const COLUMNS: &str = "id, at, item, name, method, url, status, elapsed, size, error, source, kept";

impl Db {
    pub fn add_history(&self, workspace: &str, new: &NewHistory) -> Result<i64, DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute(
            "INSERT INTO history (workspace, at, item, parent, name, method, url, status, elapsed,
                                  size, error, source, request, report, folded)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                workspace,
                new.at,
                new.item,
                new.parent,
                new.name,
                new.method,
                new.url,
                new.status,
                new.elapsed,
                new.size,
                new.error,
                new.source,
                new.request.to_string(),
                new.report.to_string(),
                search::searchable(&new.name, &new.url),
            ],
        )?;
        let id = change.last_insert_rowid();
        if !new.body.is_empty() {
            change.execute(
                "INSERT INTO history_body (history, body) VALUES (?1, ?2)",
                params![id, new.body],
            )?;
        }
        change.commit()?;
        Ok(id)
    }

    /// Stores the intact request when the one in `request` was redacted.
    pub fn seal_history_request(&self, key: &Key, id: i64, request: &Value) -> Result<(), DbError> {
        let sealed = key.seal(&place(id), &request.to_string())?;
        self.lock().execute(
            "UPDATE history SET sealed = ?2 WHERE id = ?1",
            params![id, sealed],
        )?;
        Ok(())
    }

    /// `None` when `request` already holds the intact copy.
    pub fn exact_history_request(&self, key: &Key, id: i64) -> Result<Option<Value>, DbError> {
        let sealed: Option<Vec<u8>> = self
            .lock()
            .prepare_cached("SELECT sealed FROM history WHERE id = ?1")?
            .query_row([id], |row| row.get(0))
            .optional()?
            .flatten();
        let Some(sealed) = sealed else {
            return Ok(None);
        };
        Ok(Some(serde_json::from_str(&key.open(&place(id), &sealed)?)?))
    }

    /// Newest first.
    pub fn history(
        &self,
        workspace: &str,
        filter: &HistoryFilter,
    ) -> Result<Vec<HistoryEntry>, DbError> {
        let (found, values) = filter.sql(workspace)?;
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM history WHERE id IN ({found}) ORDER BY id DESC"
        ))?;
        let rows = query.query_map(params_from_iter(values), read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn history_detail(
        &self,
        workspace: &str,
        id: i64,
    ) -> Result<Option<HistoryDetail>, DbError> {
        let found = self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS}, parent, request, report, sealed IS NOT NULL FROM history
                 WHERE id = ?1 AND workspace = ?2 AND removed_at IS NULL"
            ))?
            .query_row(params![id, workspace], |row| {
                Ok((
                    read(row)?,
                    row.get(12)?,
                    row.get::<_, String>(13)?,
                    row.get::<_, String>(14)?,
                    row.get(15)?,
                ))
            })
            .optional()?;
        let Some((entry, parent, request, report, sealed)) = found else {
            return Ok(None);
        };
        Ok(Some(HistoryDetail {
            entry,
            parent,
            request: serde_json::from_str(&request)?,
            report: serde_json::from_str(&report)?,
            sealed,
        }))
    }

    /// Sent addresses containing `text`, which has been through [`fold`]. Matches at the start of the
    /// host name come first, then the newest; at most `limit` addresses.
    pub fn sent_addresses(
        &self,
        workspace: &str,
        text: &str,
        limit: u32,
    ) -> Result<Vec<SentAddress>, DbError> {
        let connection = self.lock();
        // The first line of `folded` is the request name, not the address.
        let mut query = connection.prepare_cached(
            "SELECT method, url, item, max(id), max(at), count(*)
             FROM history INDEXED BY history_by_address
             WHERE workspace = ?1 AND removed_at IS NULL
               AND instr(substr(folded, instr(folded, char(10)) + 1), ?2)
             GROUP BY method, url, item
             ORDER BY substr(url, instr(url, '://') + 3, length(?2)) = ?2 COLLATE NOCASE DESC,
                      max(at) DESC
             LIMIT ?3",
        )?;
        let rows = query.query_map(params![workspace, text, limit], |row| {
            Ok(SentAddress {
                method: row.get(0)?,
                url: row.get(1)?,
                item: row.get(2)?,
                last: row.get(3)?,
                at: row.get(4)?,
                times: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// `None` when the response has no body or the body was not stored.
    pub fn history_body(&self, id: i64) -> Result<Option<Vec<u8>>, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT body FROM history_body WHERE history = ?1")?
            .query_row([id], |row| row.get(0))
            .optional()?)
    }

    /// The first `most` bytes of the body at most, with the full length. `None` as [`Db::history_body`].
    pub fn history_body_head(
        &self,
        id: i64,
        most: usize,
    ) -> Result<Option<(Vec<u8>, usize)>, DbError> {
        Ok(self
            .lock()
            .prepare_cached(
                "SELECT substr(body, 1, ?2), length(body) FROM history_body WHERE history = ?1",
            )?
            .query_row(params![id, most as i64], |row| {
                Ok((row.get(0)?, row.get::<_, i64>(1)? as usize))
            })
            .optional()?)
    }

    /// Removed from the list but recoverable with [`Db::restore_history`] until
    /// [`Db::purge_history`] deletes them for good.
    pub fn remove_history(&self, workspace: &str, ids: &[i64]) -> Result<(), DbError> {
        self.mark_history(workspace, ids, "removed_at = ?3", Some(now()))?;
        Ok(())
    }

    /// Returns how many rows came back; rows already deleted for good do not count.
    pub fn restore_history(&self, workspace: &str, ids: &[i64]) -> Result<usize, DbError> {
        self.mark_history(workspace, ids, "removed_at = ?3", None)
    }

    pub fn keep_history(&self, workspace: &str, ids: &[i64], kept: bool) -> Result<(), DbError> {
        self.mark_history(workspace, ids, "kept = ?3", Some(kept.into()))?;
        Ok(())
    }

    /// A draft was saved into the tree under a new ID; its sends follow.
    pub fn adopt_history(&self, workspace: &str, from: &str, to: &str) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE history SET item = ?3 WHERE workspace = ?1 AND item = ?2",
            params![workspace, from, to],
        )?;
        Ok(())
    }

    fn mark_history(
        &self,
        workspace: &str,
        ids: &[i64],
        change: &str,
        value: Option<i64>,
    ) -> Result<usize, DbError> {
        Ok(self.lock().execute(
            &format!(
                "UPDATE history SET {change}
                 WHERE workspace = ?1 AND id IN (SELECT value FROM json_each(?2))"
            ),
            params![workspace, serde_json::to_string(ids)?, value],
        )?)
    }

    /// Deletes for good the rows the user removed before `before`.
    pub fn purge_history(&self, before: i64) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM history WHERE removed_at <= ?1", [before])?;
        Ok(())
    }

    /// Deletes everything except pinned rows and gives the space back to the disk.
    pub fn clear_history(&self, workspace: &str) -> Result<(), DbError> {
        let connection = self.lock();
        connection.execute(
            "DELETE FROM history WHERE workspace = ?1 AND (NOT kept OR removed_at IS NOT NULL)",
            [workspace],
        )?;
        connection.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    /// Keeps only the newest `keep` unpinned rows.
    pub fn trim_history(&self, workspace: &str, keep: u32) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM history WHERE workspace = ?1 AND NOT kept AND id <= (
                 SELECT id FROM history WHERE workspace = ?1 AND NOT kept AND removed_at IS NULL
                 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
            params![workspace, keep],
        )?;
        Ok(())
    }

    pub fn history_usage(&self, workspace: &str) -> Result<HistoryUsage, DbError> {
        // `octet_length` reads only the row header, not the whole content.
        Ok(self.lock().query_row(
            "SELECT count(*), coalesce(sum(kept), 0),
                    coalesce(sum(octet_length(request) + octet_length(report)
                        + coalesce(octet_length(sealed), 0) + coalesce(octet_length(body), 0)), 0)
             FROM history LEFT JOIN history_body ON history_body.history = history.id
             WHERE workspace = ?1 AND removed_at IS NULL",
            [workspace],
            |row| {
                Ok(HistoryUsage {
                    count: row.get(0)?,
                    kept: row.get(1)?,
                    bytes: row.get(2)?,
                })
            },
        )?)
    }
}

/// Binds a ciphertext to its own row.
fn place(id: i64) -> String {
    format!("history/{id}")
}

fn read(row: &Row<'_>) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: row.get(0)?,
        at: row.get(1)?,
        item: row.get(2)?,
        name: row.get(3)?,
        method: row.get(4)?,
        url: row.get(5)?,
        status: row.get(6)?,
        elapsed: row.get(7)?,
        size: row.get(8)?,
        error: row.get(9)?,
        source: row.get(10)?,
        kept: row.get(11)?,
    })
}
