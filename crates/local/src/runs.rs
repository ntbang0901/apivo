//! Các lần chạy collection. Kết quả được ghi dần, nên tắt app giữa chừng vẫn còn phần đã chạy.

use std::io::{Read, Write};

use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use rusqlite::{OptionalExtension, Row, params};
use serde_json::Value;

use crate::{Db, DbError, now};

/// Lần chạy đang diễn ra.
pub const RUNNING: &str = "running";
/// App tắt khi lần chạy chưa xong.
pub const INTERRUPTED: &str = "interrupted";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewRun {
    pub at: i64,
    pub name: String,
    pub targets: Vec<String>,
    pub environment: Option<String>,
    pub environment_name: String,
    pub source: String,
    pub state: String,
    pub config: Value,
    pub items: Value,
    pub counts: Value,
    /// ID monitor đã chạy lần này.
    pub monitor: Option<String>,
    /// Vì sao monitor chạy.
    pub trigger: Option<String>,
    /// Mốc giờ theo lịch mà lần chạy này phục vụ.
    pub slot: Option<i64>,
}

/// Một lần chạy, chưa kèm kết quả của từng request.
#[derive(Clone, Debug, PartialEq)]
pub struct RunRecord {
    pub id: i64,
    pub at: i64,
    pub name: String,
    pub targets: Vec<String>,
    pub environment: Option<String>,
    pub environment_name: String,
    pub source: String,
    pub state: String,
    /// Mili giây.
    pub elapsed: f64,
    pub counts: Value,
    pub monitor: Option<String>,
    pub trigger: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunDetail {
    pub record: RunRecord,
    pub config: Value,
    pub items: Value,
    pub summary: Option<Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewRunItem {
    pub seq: u32,
    /// JSON của dòng trong danh sách.
    pub row: String,
    /// JSON của phần chi tiết.
    pub detail: Vec<u8>,
    pub body: Option<Vec<u8>>,
}

pub(crate) const COLUMNS: &str = "id, at, name, targets, environment, environment_name, source,
    state, elapsed, counts, monitor, \"trigger\"";

impl Db {
    pub fn start_run(&self, workspace: &str, new: &NewRun) -> Result<i64, DbError> {
        let connection = self.lock();
        connection.execute(
            "INSERT INTO run (workspace, at, name, targets, environment, environment_name, source,
                              state, config, items, counts, monitor, \"trigger\", slot)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                workspace,
                new.at,
                new.name,
                serde_json::to_string(&new.targets)?,
                new.environment,
                new.environment_name,
                new.source,
                new.state,
                new.config.to_string(),
                new.items.to_string(),
                new.counts.to_string(),
                new.monitor,
                new.trigger,
                new.slot,
            ],
        )?;
        Ok(connection.last_insert_rowid())
    }

    /// Ghi cả loạt trong một lượt: mỗi lượt là một lần chờ đĩa.
    pub fn add_run_items(
        &self,
        run: i64,
        items: &[NewRunItem],
        counts: &Value,
        elapsed: f64,
    ) -> Result<(), DbError> {
        // Nén trước khi giữ khóa, để cửa sổ đang đọc lịch sử không phải đợi.
        let packed: Vec<_> = items
            .iter()
            .map(|item| (pack(&item.detail), item.body.as_deref().map(pack)))
            .collect();
        let mut connection = self.lock();
        let change = connection.transaction()?;
        {
            let mut row = change
                .prepare_cached("INSERT INTO run_item (run, seq, row) VALUES (?1, ?2, ?3)")?;
            let mut detail = change.prepare_cached(
                "INSERT INTO run_detail (run, seq, detail, body) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (item, (own, body)) in items.iter().zip(packed) {
                row.execute(params![run, item.seq, item.row])?;
                detail.execute(params![run, item.seq, own, body])?;
            }
            change.execute(
                "UPDATE run SET counts = ?2, elapsed = ?3 WHERE id = ?1",
                params![run, counts.to_string(), elapsed],
            )?;
        }
        change.commit()?;
        Ok(())
    }

    pub fn finish_run(
        &self,
        run: i64,
        state: &str,
        elapsed: f64,
        counts: &Value,
        summary: &Value,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE run SET state = ?2, elapsed = ?3, counts = ?4, summary = ?5 WHERE id = ?1",
            params![run, state, elapsed, counts.to_string(), summary.to_string()],
        )?;
        Ok(())
    }

    /// Mới chạy đứng trước. Lần chạy của monitor không nằm trong danh sách này.
    pub fn runs(&self, workspace: &str) -> Result<Vec<RunRecord>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM run
             WHERE workspace = ?1 AND removed_at IS NULL AND monitor IS NULL
             ORDER BY at DESC, id DESC"
        ))?;
        let rows = query.query_map([workspace], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn run(&self, workspace: &str, id: i64) -> Result<Option<RunDetail>, DbError> {
        let found = self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS}, config, items, summary FROM run
                 WHERE id = ?1 AND workspace = ?2 AND removed_at IS NULL"
            ))?
            .query_row(params![id, workspace], |row| {
                Ok((
                    read(row)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, String>(13)?,
                    row.get::<_, Option<String>>(14)?,
                ))
            })
            .optional()?;
        let Some((record, config, items, summary)) = found else {
            return Ok(None);
        };
        Ok(Some(RunDetail {
            record,
            config: serde_json::from_str(&config)?,
            items: serde_json::from_str(&items)?,
            summary: summary.as_deref().map(serde_json::from_str).transpose()?,
        }))
    }

    /// JSON của các dòng, bắt đầu từ dòng thứ `from`.
    pub fn run_rows(&self, run: i64, from: u32, limit: u32) -> Result<Vec<String>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT row FROM run_item WHERE run = ?1 AND seq >= ?2 ORDER BY seq LIMIT ?3",
        )?;
        let rows = query.query_map(params![run, from, limit], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Phần chi tiết và body, đã giải nén.
    pub fn run_item(&self, run: i64, seq: u32) -> Result<Option<RunPart>, DbError> {
        let found: Option<(Vec<u8>, Option<Vec<u8>>)> = self
            .lock()
            .prepare_cached("SELECT detail, body FROM run_detail WHERE run = ?1 AND seq = ?2")?
            .query_row(params![run, seq], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        let Some((detail, body)) = found else {
            return Ok(None);
        };
        Ok(Some(RunPart {
            detail: unpack(&detail)?,
            body: body.as_deref().map(unpack).transpose()?,
        }))
    }

    /// Còn đưa lại được bằng [`Db::restore_runs`], cho tới khi [`Db::purge_runs`] xóa hẳn.
    pub fn remove_runs(&self, workspace: &str, ids: &[i64]) -> Result<usize, DbError> {
        self.mark_runs(workspace, ids, Some(now()))
    }

    /// Trả về số lần chạy đã đưa lại.
    pub fn restore_runs(&self, workspace: &str, ids: &[i64]) -> Result<usize, DbError> {
        self.mark_runs(workspace, ids, None)
    }

    fn mark_runs(
        &self,
        workspace: &str,
        ids: &[i64],
        removed_at: Option<i64>,
    ) -> Result<usize, DbError> {
        Ok(self.lock().execute(
            "UPDATE run SET removed_at = ?3
             WHERE workspace = ?1 AND state <> 'running' AND monitor IS NULL
               AND id IN (SELECT value FROM json_each(?2))",
            params![workspace, serde_json::to_string(ids)?, removed_at],
        )?)
    }

    /// Xóa hẳn những lần chạy người dùng đã xóa trước `before`.
    pub fn purge_runs(&self, before: i64) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM run WHERE removed_at <= ?1 AND monitor IS NULL",
            [before],
        )?;
        Ok(())
    }

    /// Chỉ giữ `keep` lần ghi vào sau cùng. Không tính theo giờ chạy, vì file kết quả cũ vừa mở ra thì
    /// người dùng đang cần.
    pub fn trim_runs(&self, workspace: &str, keep: u32) -> Result<usize, DbError> {
        Ok(self.lock().execute(
            "DELETE FROM run WHERE workspace = ?1 AND state <> 'running' AND id IN (
                 SELECT id FROM run WHERE workspace = ?1 AND removed_at IS NULL AND monitor IS NULL
                 ORDER BY id DESC LIMIT -1 OFFSET ?2)",
            params![workspace, keep],
        )?)
    }

    /// Lúc mở app thì không còn lần chạy nào của app đang diễn ra cả. Lần chạy của monitor thì có thể
    /// đang chạy ở tiến trình nền, nên nó được xét riêng qua khóa của monitor.
    pub(crate) fn interrupt_runs(&self) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE run SET state = ?1 WHERE state = ?2 AND monitor IS NULL",
            [INTERRUPTED, RUNNING],
        )?;
        Ok(())
    }

    /// Lần chạy của một monitor đã chết giữa chừng. Trả về ID những lần vừa đóng lại.
    pub fn interrupt_monitor_runs(
        &self,
        workspace: &str,
        monitor: &str,
    ) -> Result<Vec<i64>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "UPDATE run SET state = ?3 WHERE workspace = ?1 AND monitor = ?2 AND state = ?4
             RETURNING id",
        )?;
        let ids = query.query_map(params![workspace, monitor, INTERRUPTED, RUNNING], |row| {
            row.get(0)
        })?;
        Ok(ids.collect::<Result<_, _>>()?)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunPart {
    pub detail: Vec<u8>,
    /// `None` khi response không có body hoặc body không được giữ.
    pub body: Option<Vec<u8>>,
}

pub(crate) fn pack(bytes: &[u8]) -> Vec<u8> {
    let mut packer = DeflateEncoder::new(vec![], Compression::fast());
    // Ghi vào bộ nhớ thì không hỏng được.
    let _ = packer.write_all(bytes);
    packer.finish().unwrap_or_default()
}

pub(crate) fn unpack(bytes: &[u8]) -> Result<Vec<u8>, DbError> {
    let mut found = vec![];
    DeflateDecoder::new(bytes)
        .read_to_end(&mut found)
        .map_err(|error| DbError::Json(serde_json::Error::io(error)))?;
    Ok(found)
}

pub(crate) fn read(row: &Row<'_>) -> rusqlite::Result<RunRecord> {
    let json = |at: usize| row.get::<_, String>(at);
    Ok(RunRecord {
        id: row.get(0)?,
        at: row.get(1)?,
        name: row.get(2)?,
        targets: serde_json::from_str(&json(3)?).unwrap_or_default(),
        environment: row.get(4)?,
        environment_name: row.get(5)?,
        source: row.get(6)?,
        state: row.get(7)?,
        elapsed: row.get(8)?,
        counts: serde_json::from_str(&json(9)?).unwrap_or_default(),
        monitor: row.get(10)?,
        trigger: row.get(11)?,
    })
}
