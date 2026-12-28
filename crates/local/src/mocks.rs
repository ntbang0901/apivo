//! Mock runs and their call logs.

use rusqlite::{OptionalExtension, Row, params, params_from_iter, types::Value as Sql};
use serde_json::Value;

use crate::{
    Db, DbError, INTERRUPTED, RUNNING, now,
    runs::{pack, unpack},
};

/// Latest calls kept per run.
pub const KEPT_CALLS: u64 = 5000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewMockRun {
    pub kind: String,
    pub owner: String,
    pub name: String,
    pub source: String,
    pub port: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MockRunRecord {
    pub id: i64,
    pub owner: String,
    pub name: String,
    pub source: String,
    pub at: i64,
    pub ended_at: Option<i64>,
    pub state: String,
    pub port: u16,
    pub counts: Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MockCallRow {
    pub seq: u64,
    pub at: i64,
    pub kind: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    /// JSON of the list row.
    pub row: String,
    /// JSON of the detail part.
    pub detail: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MockCallFilter {
    pub method: String,
    pub kind: String,
    /// Status range; 0 means no answer.
    pub status: Option<(u16, u16)>,
    pub since: Option<i64>,
    pub until: Option<i64>,
    /// Only calls older than this number.
    pub before: Option<u64>,
    /// Include details. They can be half a MB per row, so lists usually skip them.
    pub with_detail: bool,
}

const COLUMNS: &str = "id, owner, name, source, at, ended_at, state, port, counts";

impl Db {
    pub fn start_mock_run(&self, workspace: &str, new: &NewMockRun) -> Result<i64, DbError> {
        let connection = self.lock();
        connection.execute(
            "INSERT INTO mock_run (workspace, kind, owner, name, source, at, state, port, counts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '{}')",
            params![
                workspace,
                new.kind,
                new.owner,
                new.name,
                new.source,
                now(),
                RUNNING,
                new.port
            ],
        )?;
        Ok(connection.last_insert_rowid())
    }

    /// The port the run actually listens on, which differs from the file's when that one is busy.
    pub fn set_mock_run_port(&self, run: i64, port: u16) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE mock_run SET port = ?2 WHERE id = ?1",
            params![run, port],
        )?;
        Ok(())
    }

    /// Writes a batch, updates the counts and drops calls beyond the limit.
    pub fn add_mock_calls(
        &self,
        run: i64,
        calls: &[MockCallRow],
        counts: &Value,
    ) -> Result<(), DbError> {
        // Compress before taking the lock.
        let packed: Vec<_> = calls
            .iter()
            .map(|call| call.detail.as_deref().map(pack))
            .collect();
        let mut connection = self.lock();
        let change = connection.transaction()?;
        {
            let mut insert = change.prepare_cached(
                "INSERT OR REPLACE INTO mock_call
                     (run, seq, at, kind, method, path, status, row, detail)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for (call, detail) in calls.iter().zip(packed) {
                insert.execute(params![
                    run,
                    call.seq as i64,
                    call.at,
                    call.kind,
                    call.method,
                    call.path,
                    call.status,
                    call.row,
                    detail
                ])?;
            }
            if let Some(newest) = calls.iter().map(|call| call.seq).max() {
                change.execute(
                    "DELETE FROM mock_call WHERE run = ?1 AND seq <= ?2",
                    params![run, newest.saturating_sub(KEPT_CALLS) as i64],
                )?;
            }
            change.execute(
                "UPDATE mock_run SET counts = ?2 WHERE id = ?1",
                params![run, counts.to_string()],
            )?;
        }
        change.commit()?;
        Ok(())
    }

    pub fn finish_mock_run(&self, run: i64, state: &str) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE mock_run SET state = ?2, ended_at = ?3 WHERE id = ?1",
            params![run, state, now()],
        )?;
        Ok(())
    }

    /// Newest first. An empty `owner` means every mock.
    pub fn mock_runs(
        &self,
        workspace: &str,
        owner: Option<&str>,
    ) -> Result<Vec<MockRunRecord>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM mock_run
             WHERE workspace = ?1 AND removed_at IS NULL AND (?2 IS NULL OR owner = ?2)
             ORDER BY id DESC"
        ))?;
        let rows = query.query_map(params![workspace, owner], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn mock_run(&self, workspace: &str, id: i64) -> Result<Option<MockRunRecord>, DbError> {
        Ok(self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM mock_run
                 WHERE id = ?1 AND workspace = ?2 AND removed_at IS NULL"
            ))?
            .query_row(params![id, workspace], read)
            .optional()?)
    }

    /// Latest call first.
    pub fn mock_calls(
        &self,
        run: i64,
        filter: &MockCallFilter,
        limit: u32,
    ) -> Result<Vec<MockCallRow>, DbError> {
        let mut wanted = vec!["run = ?"];
        let mut values: Vec<Sql> = vec![run.into()];
        let mut only = |clause: &'static str, value: Sql| {
            wanted.push(clause);
            values.push(value);
        };
        if !filter.method.is_empty() {
            only("method = ? COLLATE NOCASE", filter.method.clone().into());
        }
        if !filter.kind.is_empty() {
            only("kind = ?", filter.kind.clone().into());
        }
        if let Some((from, to)) = filter.status {
            only("status >= ?", i64::from(from).into());
            only("status <= ?", i64::from(to).into());
        }
        if let Some(since) = filter.since {
            only("at >= ?", since.into());
        }
        if let Some(until) = filter.until {
            only("at <= ?", until.into());
        }
        if let Some(before) = filter.before {
            only("seq < ?", (before as i64).into());
        }
        values.push(i64::from(limit).into());
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT seq, at, kind, method, path, status, row, {} FROM mock_call
             WHERE {} ORDER BY seq DESC LIMIT ?",
            if filter.with_detail { "detail" } else { "NULL" },
            wanted.join(" AND ")
        ))?;
        let rows = query.query_map(params_from_iter(values), read_call)?;
        rows.map(|row| opened(row?)).collect()
    }

    pub fn mock_call(&self, run: i64, seq: u64) -> Result<Option<MockCallRow>, DbError> {
        let found = self
            .lock()
            .prepare_cached(
                "SELECT seq, at, kind, method, path, status, row, detail FROM mock_call
                 WHERE run = ?1 AND seq = ?2",
            )?
            .query_row(params![run, seq as i64], read_call)
            .optional()?;
        found.map(opened).transpose()
    }

    pub fn clear_mock_calls(&self, workspace: &str, run: i64) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM mock_call WHERE run IN
                 (SELECT id FROM mock_run WHERE id = ?1 AND workspace = ?2)",
            params![run, workspace],
        )?;
        self.flush()
    }

    /// Recoverable with [`Db::restore_mock_runs`] until the next launch.
    pub fn remove_mock_runs(&self, workspace: &str, ids: &[i64]) -> Result<usize, DbError> {
        self.mark_mock_runs(workspace, ids, Some(now()))
    }

    pub fn restore_mock_runs(&self, workspace: &str, ids: &[i64]) -> Result<usize, DbError> {
        self.mark_mock_runs(workspace, ids, None)
    }

    fn mark_mock_runs(
        &self,
        workspace: &str,
        ids: &[i64],
        removed_at: Option<i64>,
    ) -> Result<usize, DbError> {
        Ok(self.lock().execute(
            "UPDATE mock_run SET removed_at = ?3
             WHERE workspace = ?1 AND state <> 'running'
               AND id IN (SELECT value FROM json_each(?2))",
            params![workspace, serde_json::to_string(ids)?, removed_at],
        )?)
    }

    pub(crate) fn purge_mock_runs(&self) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM mock_run WHERE removed_at IS NOT NULL", [])?;
        Ok(())
    }

    /// Keeps the latest `keep` runs of a mock. Mocks of collection runs are counted separately, so
    /// repeated runs do not push out the log the user is reading.
    pub fn trim_mock_runs(&self, workspace: &str, owner: &str, keep: u32) -> Result<(), DbError> {
        let connection = self.lock();
        for of_runs in [true, false] {
            connection.execute(
                "DELETE FROM mock_run WHERE state <> 'running' AND id IN (
                     SELECT id FROM mock_run
                     WHERE workspace = ?1 AND owner = ?2 AND (source = 'run') = ?3
                       AND removed_at IS NULL
                     ORDER BY id DESC LIMIT -1 OFFSET ?4)",
                params![workspace, owner, of_runs, keep],
            )?;
        }
        Ok(())
    }

    /// At launch no mock of the app is running. CLI mocks may still be listening.
    pub(crate) fn interrupt_mock_runs(&self) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE mock_run SET state = ?1 WHERE state = ?2 AND source <> 'cli'",
            [INTERRUPTED, RUNNING],
        )?;
        Ok(())
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<MockRunRecord> {
    let counts: String = row.get(8)?;
    Ok(MockRunRecord {
        id: row.get(0)?,
        owner: row.get(1)?,
        name: row.get(2)?,
        source: row.get(3)?,
        at: row.get(4)?,
        ended_at: row.get(5)?,
        state: row.get(6)?,
        port: row.get(7)?,
        counts: serde_json::from_str(&counts).unwrap_or_default(),
    })
}

/// The detail part stays compressed so it can be unpacked outside the lock.
fn read_call(row: &Row<'_>) -> rusqlite::Result<MockCallRow> {
    Ok(MockCallRow {
        seq: row.get::<_, i64>(0)? as u64,
        at: row.get(1)?,
        kind: row.get(2)?,
        method: row.get(3)?,
        path: row.get(4)?,
        status: row.get(5)?,
        row: row.get(6)?,
        detail: row.get(7)?,
    })
}

fn opened(mut call: MockCallRow) -> Result<MockCallRow, DbError> {
    call.detail = call.detail.as_deref().map(unpack).transpose()?;
    Ok(call)
}
