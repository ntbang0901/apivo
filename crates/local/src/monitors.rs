//! Trạng thái của monitor trên máy này và kết quả từng lượt của nó. Định nghĩa monitor nằm trong
//! workspace, không nằm ở đây.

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
    /// Đường dẫn trong workspace của file đã xóa.
    pub removed_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewPoint {
    pub run: Option<i64>,
    pub at: i64,
    pub slot: Option<i64>,
    pub trigger: String,
    pub outcome: String,
    pub note: String,
    /// Mili giây.
    pub elapsed: u32,
    pub requests: u32,
    pub bad: u32,
    pub tests: u32,
    pub tests_failed: u32,
    pub average: Option<u32>,
    /// JSON.
    pub items: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointRow {
    pub id: i64,
    pub monitor: String,
    pub point: NewPoint,
}

/// Lọc các lượt của một monitor. Trường trống là không lọc theo nó.
#[derive(Clone, Debug, Default)]
pub struct PointFilter {
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// Chỉ những lượt cũ hơn lượt có ID này, để đọc trang tiếp theo.
    pub before: Option<i64>,
    pub limit: Option<u32>,
    pub outcomes: Vec<String>,
    pub triggers: Vec<String>,
}

const MONITOR: &str = "workspace, monitor, enabled, since, handled, schedule, failures, health,
    removed_at, removed, removed_path";
const POINT: &str =
    "id, monitor, run, at, slot, \"trigger\", outcome, note, elapsed, requests, bad,
    tests, tests_failed, average, items";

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

    /// Của một workspace, kể cả monitor đã xóa.
    pub fn monitor_rows(&self, workspace: &str) -> Result<Vec<MonitorRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {MONITOR} FROM monitor WHERE workspace = ?1"
        ))?;
        let rows = query.query_map([workspace], read_monitor)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Mọi monitor đang bật trên máy này, ở mọi workspace.
    pub fn enabled_monitors(&self) -> Result<Vec<MonitorRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {MONITOR} FROM monitor WHERE enabled = 1 AND removed_at IS NULL
             ORDER BY workspace, monitor"
        ))?;
        let rows = query.query_map([], read_monitor)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Bật hay tắt chạy trên máy này. Vừa bật hoặc đổi lịch thì tính từ `now`, không chạy bù.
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
                 since = iif(enabled < ?3 OR schedule <> ?4, ?5, since),
                 handled = iif(enabled < ?3 OR schedule <> ?4, ?5, handled),
                 enabled = ?3, schedule = ?4",
            params![workspace, monitor, on, schedule, now],
        )?;
        Ok(())
    }

    /// Nhận mốc giờ `slot`. `false` nghĩa là tiến trình khác hay lượt trước đã nhận nó rồi.
    pub fn claim_slot(&self, workspace: &str, monitor: &str, slot: i64) -> Result<bool, DbError> {
        Ok(self.lock().execute(
            "UPDATE monitor SET handled = ?3
             WHERE workspace = ?1 AND monitor = ?2 AND handled < ?3",
            params![workspace, monitor, slot],
        )? == 1)
    }

    /// Đồng hồ máy bị chỉnh lùi: mốc cũ nằm ở tương lai sẽ chặn mọi lượt tới.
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

    /// Giữ lại chữ của file vừa xóa. Trạng thái bật được giữ nguyên để khôi phục.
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

    /// Bỏ dấu đã xóa. Lượt lỡ trong lúc nằm trong thùng không chạy bù.
    pub fn unbin_monitor(&self, workspace: &str, monitor: &str, now: i64) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE monitor
             SET removed_at = NULL, removed = NULL, removed_path = NULL, since = ?3, handled = ?3
             WHERE workspace = ?1 AND monitor = ?2",
            params![workspace, monitor, now],
        )?;
        Ok(())
    }

    /// Xóa hẳn những monitor đã xóa trước `before`, cùng kết quả, lần chạy và giá trị chép từ két.
    pub fn purge_monitors(&self, before: i64) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        let gone = "SELECT workspace, monitor FROM monitor WHERE removed_at <= ?1";
        for sql in [
            format!("DELETE FROM monitor_point WHERE (workspace, monitor) IN ({gone})"),
            format!("DELETE FROM run WHERE (workspace, monitor) IN ({gone})"),
            "DELETE FROM secret WHERE owner IN (
                SELECT 'monitor/' || workspace || '/' || monitor FROM monitor WHERE removed_at <= ?1)"
                .to_owned(),
            "DELETE FROM monitor WHERE removed_at <= ?1".to_owned(),
        ] {
            change.execute(&sql, [before])?;
        }
        change.commit()?;
        Ok(())
    }

    pub fn add_point(
        &self,
        workspace: &str,
        monitor: &str,
        point: &NewPoint,
    ) -> Result<i64, DbError> {
        let connection = self.lock();
        connection.execute(
            "INSERT INTO monitor_point (workspace, monitor, run, at, slot, \"trigger\", outcome, note,
                elapsed, requests, bad, tests, tests_failed, average, items)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                workspace,
                monitor,
                point.run,
                point.at,
                point.slot,
                point.trigger,
                point.outcome,
                point.note,
                point.elapsed,
                point.requests,
                point.bad,
                point.tests,
                point.tests_failed,
                point.average,
                point.items,
            ],
        )?;
        Ok(connection.last_insert_rowid())
    }

    /// Mới đứng trước.
    pub fn points(
        &self,
        workspace: &str,
        monitor: &str,
        filter: &PointFilter,
    ) -> Result<Vec<PointRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {POINT} FROM monitor_point
             WHERE workspace = ?1 AND monitor = ?2
               AND (?3 IS NULL OR at >= ?3) AND (?4 IS NULL OR at < ?4)
               AND (?5 IS NULL OR id < ?5)
               AND (?6 = '[]' OR outcome IN (SELECT value FROM json_each(?6)))
               AND (?7 = '[]' OR \"trigger\" IN (SELECT value FROM json_each(?7)))
             ORDER BY id DESC LIMIT ?8"
        ))?;
        let rows = query.query_map(
            params![
                workspace,
                monitor,
                filter.from,
                filter.to,
                filter.before,
                serde_json::to_string(&filter.outcomes)?,
                serde_json::to_string(&filter.triggers)?,
                filter.limit.map_or(-1, i64::from),
            ],
            read_point,
        )?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Bỏ những lượt cũ hơn `before` và chỉ giữ `most` lượt mới nhất.
    pub fn prune_points(
        &self,
        workspace: &str,
        monitor: &str,
        before: i64,
        most: u32,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM monitor_point WHERE workspace = ?1 AND monitor = ?2 AND (at < ?3 OR id <= (
                 SELECT id FROM monitor_point WHERE workspace = ?1 AND monitor = ?2
                 ORDER BY id DESC LIMIT 1 OFFSET ?4))",
            params![workspace, monitor, before, most],
        )?;
        Ok(())
    }

    /// Giữ chi tiết của `keep` lần chạy mới nhất, và của `keep_bad` lần mới nhất có lượt mang một
    /// trong các kết quả `bad`.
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

    /// Các lần chạy còn giữ của một monitor, mới đứng trước.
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

    /// Những monitor còn lần chạy ghi là đang chạy, theo cặp workspace và monitor.
    pub fn running_monitors(&self) -> Result<Vec<(String, String)>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT DISTINCT workspace, monitor FROM run
             WHERE state = 'running' AND monitor IS NOT NULL",
        )?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Đổi khi một tiến trình khác vừa ghi vào cơ sở dữ liệu.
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

fn read_point(row: &Row<'_>) -> rusqlite::Result<PointRow> {
    Ok(PointRow {
        id: row.get(0)?,
        monitor: row.get(1)?,
        point: NewPoint {
            run: row.get(2)?,
            at: row.get(3)?,
            slot: row.get(4)?,
            trigger: row.get(5)?,
            outcome: row.get(6)?,
            note: row.get(7)?,
            elapsed: row.get(8)?,
            requests: row.get(9)?,
            bad: row.get(10)?,
            tests: row.get(11)?,
            tests_failed: row.get(12)?,
            average: row.get(13)?,
            items: row.get(14)?,
        },
    })
}
