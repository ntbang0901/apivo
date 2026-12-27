//! Kết quả từng lượt của một monitor: một dòng nhẹ, sống lâu hơn phần chi tiết của lần chạy.

use rusqlite::{Row, params};

use crate::{Db, DbError};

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

const POINT: &str =
    "id, monitor, run, at, slot, \"trigger\", outcome, note, elapsed, requests, bad,
    tests, tests_failed, average, items";

impl Db {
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
