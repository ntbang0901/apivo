//! Trạng thái của monitor trên máy này. Định nghĩa monitor nằm trong workspace, không nằm ở đây.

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

    /// Bật hay tắt chạy trên máy này. Vừa bật hoặc đổi lịch thì tính từ `now`, không chạy bù. Chỉ gọi
    /// khi monitor còn file, nên dấu đã xóa, nếu có, là của lần trước Git đưa file về.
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

    /// File vừa đổi lịch: tính từ `now`, không chạy bù. Khác [`Db::enable_monitor`] ở chỗ không bật lại
    /// cái người dùng vừa tạm dừng hay xóa.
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

    /// Nhận mốc giờ `slot`. `false` nghĩa là tiến trình khác hay lượt trước đã nhận nó rồi, hoặc
    /// monitor đã bị tạm dừng hay xóa trong lúc lượt đó đang đợi.
    pub fn claim_slot(&self, workspace: &str, monitor: &str, slot: i64) -> Result<bool, DbError> {
        Ok(self.lock().execute(
            "UPDATE monitor SET handled = ?3
             WHERE workspace = ?1 AND monitor = ?2 AND handled < ?3
               AND enabled = 1 AND removed_at IS NULL",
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

    /// Monitor đã xóa trước `before`, ở mọi workspace.
    pub fn binned_monitors(&self, before: i64) -> Result<Vec<MonitorRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {MONITOR} FROM monitor WHERE removed_at <= ?1"
        ))?;
        let rows = query.query_map([before], read_monitor)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Xóa hẳn một monitor đã xóa, cùng kết quả, lần chạy và giá trị chép từ két. Không làm gì khi nó
    /// vừa được lấy lại.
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
