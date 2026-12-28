//! Monitor state on this machine. Monitor definitions live in the workspace, not here.

use rusqlite::{OptionalExtension, Row, params};

use crate::{Db, DbError, RunRecord, runs};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorRow {
    pub workspace: String,
    pub monitor: String,
    pub enabled: bool,
    pub since: i64,
    pub handled: i64,
    pub schedule: String,
    pub failures: u32,
    pub health: String,
    pub removed_at: Option<i64>,
    pub removed: Option<String>,
    /// Workspace path of the deleted file.
    pub removed_path: Option<String>,
}

const MONITOR: &str = "workspace, monitor, enabled, since, handled, schedule, failures, health,
    removed_at, removed, removed_path";

impl Db {
    pub fn monitor_row(
        &self,
        workspace: &str,
        monitor: &str,
    ) -> Result<Option<MonitorRow>, DbError> {
        Ok(self
            .lock()
            .prepare_cached(&format!(
                "SELECT {MONITOR} FROM monitor WHERE workspace = ?1 AND monitor = ?2"
            ))?
            .query_row([workspace, monitor], read_monitor)
            .optional()?)
    }

    /// Of one workspace, deleted monitors included.
    pub fn monitor_rows(&self, workspace: &str) -> Result<Vec<MonitorRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {MONITOR} FROM monitor WHERE workspace = ?1"
        ))?;
        let rows = query.query_map([workspace], read_monitor)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every monitor enabled on this machine, across workspaces.
    pub fn enabled_monitors(&self) -> Result<Vec<MonitorRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {MONITOR} FROM monitor WHERE enabled = 1 AND removed_at IS NULL
             ORDER BY workspace, monitor"
        ))?;
        let rows = query.query_map([], read_monitor)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Turns running on this machine on or off. Enabling or rescheduling counts from `now` with no
    /// catch-up. Only call while the file exists, so a deleted mark is from before Git restored it.
    pub fn enable_monitor(
        &self,
        workspace: &str,
        monitor: &str,
        on: bool,
        schedule: &str,
        now: i64,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO monitor (workspace, monitor, enabled, since, handled, schedule)
             VALUES (?1, ?2, ?3, ?5, ?5, ?4)
             ON CONFLICT (workspace, monitor) DO UPDATE SET
                 since = iif(enabled < ?3 OR schedule <> ?4 OR removed_at NOT NULL, ?5, since),
                 handled = iif(enabled < ?3 OR schedule <> ?4 OR removed_at NOT NULL, ?5, handled),
                 enabled = ?3, schedule = ?4,
                 removed_at = NULL, removed = NULL, removed_path = NULL",
            params![workspace, monitor, on, schedule, now],
        )?;
        Ok(())
    }

    /// The file's schedule changed: count from `now` with no catch-up. Unlike [`Db::enable_monitor`]
    /// this does not re-enable what the user paused or deleted.
    pub fn follow_schedule(
        &self,
        workspace: &str,
        monitor: &str,
        schedule: &str,
        now: i64,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE monitor SET since = ?4, handled = ?4, schedule = ?3
             WHERE workspace = ?1 AND monitor = ?2 AND enabled = 1 AND removed_at IS NULL",
            params![workspace, monitor, schedule, now],
        )?;
        Ok(())
    }

    /// Claims the time `slot`. `false` means another process or an earlier tick already has it, or
    /// the monitor was paused or deleted while this run was waiting.
    pub fn claim_slot(&self, workspace: &str, monitor: &str, slot: i64) -> Result<bool, DbError> {
        Ok(self.lock().execute(
            "UPDATE monitor SET handled = ?3
             WHERE workspace = ?1 AND monitor = ?2 AND handled < ?3
               AND enabled = 1 AND removed_at IS NULL",
            params![workspace, monitor, slot],
        )? == 1)
    }

    /// The clock was set back: a slot left in the future would block every run after it.
    pub fn rewind_slot(&self, workspace: &str, monitor: &str, now: i64) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE monitor SET handled = ?3, since = min(since, ?3)
             WHERE workspace = ?1 AND monitor = ?2",
            params![workspace, monitor, now],
        )?;
        Ok(())
    }

    pub fn set_health(
        &self,
        workspace: &str,
        monitor: &str,
        failures: u32,
        health: &str,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO monitor (workspace, monitor, failures, health) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (workspace, monitor) DO UPDATE SET failures = ?3, health = ?4",
            params![workspace, monitor, failures, health],
        )?;
        Ok(())
    }

    /// Keeps the text of the deleted file. The enabled state stays for restoring.
    pub fn bin_monitor(
        &self,
        workspace: &str,
        monitor: &str,
        text: &str,
        path: &str,
        now: i64,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO monitor (workspace, monitor, removed_at, removed, removed_path)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (workspace, monitor)
             DO UPDATE SET removed_at = ?3, removed = ?4, removed_path = ?5",
            params![workspace, monitor, now, text, path],
        )?;
        Ok(())
    }

    /// Clears the deleted mark. Runs missed while in the trash are not caught up.
    pub fn unbin_monitor(&self, workspace: &str, monitor: &str, now: i64) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE monitor
             SET removed_at = NULL, removed = NULL, removed_path = NULL, since = ?3, handled = ?3
             WHERE workspace = ?1 AND monitor = ?2",
            params![workspace, monitor, now],
        )?;
        Ok(())
    }

    /// Monitors deleted before `before`, across workspaces.
    pub fn binned_monitors(&self, before: i64) -> Result<Vec<MonitorRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {MONITOR} FROM monitor WHERE removed_at <= ?1"
        ))?;
        let rows = query.query_map([before], read_monitor)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Purges a deleted monitor with its results, runs and values copied from the vault. Does nothing
    /// when it has just been restored.
    pub fn purge_monitor(&self, workspace: &str, monitor: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        let gone = change.execute(
            "DELETE FROM monitor
             WHERE workspace = ?1 AND monitor = ?2 AND removed_at IS NOT NULL",
            [workspace, monitor],
        )?;
        if gone == 1 {
            for sql in [
                "DELETE FROM monitor_point WHERE workspace = ?1 AND monitor = ?2",
                "DELETE FROM run WHERE workspace = ?1 AND monitor = ?2",
                "DELETE FROM secret WHERE owner = 'monitor/' || ?1 || '/' || ?2",
            ] {
                change.execute(sql, [workspace, monitor])?;
            }
        }
        change.commit()?;
        Ok(())
    }

    /// Keeps the details of the latest `keep` runs, and of the latest `keep_bad` runs that have one of
    /// the `bad` outcomes.
    pub fn trim_monitor_runs(
        &self,
        workspace: &str,
        monitor: &str,
        keep: u32,
        keep_bad: u32,
        bad: &[&str],
    ) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM run WHERE workspace = ?1 AND monitor = ?2 AND state <> 'running'
               AND id NOT IN (
                 SELECT id FROM run WHERE workspace = ?1 AND monitor = ?2
                 ORDER BY id DESC LIMIT ?3)
               AND id NOT IN (
                 SELECT run FROM monitor_point
                 WHERE workspace = ?1 AND monitor = ?2 AND run IS NOT NULL
                   AND outcome IN (SELECT value FROM json_each(?5))
                 ORDER BY run DESC LIMIT ?4)",
            params![
                workspace,
                monitor,
                keep,
                keep_bad,
                serde_json::to_string(bad)?
            ],
        )?;
        Ok(())
    }

    /// Kept runs of one monitor, newest first.
    pub fn monitor_runs(
        &self,
        workspace: &str,
        monitor: &str,
        limit: u32,
    ) -> Result<Vec<RunRecord>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {} FROM run WHERE workspace = ?1 AND monitor = ?2 ORDER BY id DESC LIMIT ?3",
            runs::COLUMNS
        ))?;
        let rows = query.query_map(params![workspace, monitor, limit], runs::read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Monitors that still have a run marked as running, as workspace and monitor pairs.
    pub fn running_monitors(&self) -> Result<Vec<(String, String)>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT DISTINCT workspace, monitor FROM run
             WHERE state = 'running' AND monitor IS NOT NULL",
        )?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Changes when another process has written to the database.
    pub fn data_version(&self) -> Result<i64, DbError> {
        Ok(self
            .lock()
            .pragma_query_value(None, "data_version", |row| row.get(0))?)
    }
}

fn read_monitor(row: &Row<'_>) -> rusqlite::Result<MonitorRow> {
    Ok(MonitorRow {
        workspace: row.get(0)?,
        monitor: row.get(1)?,
        enabled: row.get(2)?,
        since: row.get(3)?,
        handled: row.get(4)?,
        schedule: row.get(5)?,
        failures: row.get(6)?,
        health: row.get(7)?,
        removed_at: row.get(8)?,
        removed: row.get(9)?,
        removed_path: row.get(10)?,
    })
}
