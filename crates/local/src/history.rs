use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{Db, DbError};

/// Một lần gửi, đủ để hiện một dòng trong lịch sử.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub at: i64,
    /// ID của request đã lưu. `null` khi gửi từ tab chưa lưu.
    pub item: Option<String>,
    pub name: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    /// Mili giây.
    pub elapsed: Option<f64>,
    /// Số byte của body sau khi giải nén.
    pub size: Option<i64>,
    pub error: Option<String>,
    /// `send` khi người dùng bấm gửi, `run` khi chạy cả collection.
    pub source: String,
    /// Người dùng đã ghim, nên không bị dọn theo thời gian.
    pub kept: bool,
}

/// Cả request như lúc bấm gửi và kết quả, để mở lại.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryDetail {
    pub entry: HistoryEntry,
    pub request: Value,
    pub report: Value,
}

#[derive(Clone, Debug, Default)]
pub struct NewHistory {
    pub at: i64,
    pub item: Option<String>,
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

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub struct HistoryFilter {
    /// Tìm trong tên và URL, không phân biệt hoa thường.
    pub text: Option<String>,
    pub method: Option<String>,
    pub item: Option<String>,
    /// Chỉ lấy những dòng cũ hơn dòng này, để tải dần khi cuộn.
    pub before: Option<i64>,
    pub limit: Option<u32>,
}

/// Một địa chỉ đã gửi, gộp mọi lần gửi giống nhau.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentAddress {
    pub method: String,
    pub url: String,
    pub item: Option<String>,
    /// ID của lần gửi mới nhất.
    pub last: i64,
    pub at: i64,
    pub times: u32,
}

const COLUMNS: &str = "id, at, item, name, method, url, status, elapsed, size, error, source, kept";
const PAGE: u32 = 200;

impl Db {
    pub fn add_history(&self, workspace: &str, new: &NewHistory) -> Result<i64, DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute(
            "INSERT INTO history (workspace, at, item, name, method, url, status, elapsed, size,
                                  error, source, request, report)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                workspace,
                new.at,
                new.item,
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

    /// Mới gửi đứng trước.
    pub fn history(
        &self,
        workspace: &str,
        filter: &HistoryFilter,
    ) -> Result<Vec<HistoryEntry>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM history
             WHERE workspace = ?1
               AND (?2 IS NULL OR instr(lower(name), lower(?2)) OR instr(lower(url), lower(?2)))
               AND (?3 IS NULL OR method = ?3)
               AND (?4 IS NULL OR item = ?4)
               AND (?5 IS NULL OR id < ?5)
             ORDER BY id DESC LIMIT ?6"
        ))?;
        let rows = query.query_map(
            params![
                workspace,
                filter.text,
                filter.method,
                filter.item,
                filter.before,
                filter.limit.unwrap_or(PAGE)
            ],
            read,
        )?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn history_detail(&self, id: i64) -> Result<Option<HistoryDetail>, DbError> {
        let found = self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS}, request, report FROM history WHERE id = ?1"
            ))?
            .query_row([id], |row| {
                Ok((
                    read(row)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, String>(13)?,
                ))
            })
            .optional()?;
        let Some((entry, request, report)) = found else {
            return Ok(None);
        };
        Ok(Some(HistoryDetail {
            entry,
            request: serde_json::from_str(&request)?,
            report: serde_json::from_str(&report)?,
        }))
    }

    /// Các địa chỉ đã gửi có chứa một trong hai chuỗi `texts`, không phân biệt hoa thường của chữ
    /// không dấu. Khớp từ đầu tên máy đứng trước, rồi tới mới gửi; lấy nhiều nhất `limit` địa chỉ.
    pub fn sent_addresses(
        &self,
        workspace: &str,
        [text, other]: [&str; 2],
        limit: u32,
    ) -> Result<Vec<SentAddress>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT method, url, item, max(id), max(at), count(*)
             FROM history INDEXED BY history_by_address
             WHERE workspace = ?1
               AND (instr(lower(url), lower(?2)) OR ?3 <> ?2 AND instr(lower(url), lower(?3)))
             GROUP BY method, url, item
             ORDER BY substr(url, instr(url, '://') + 3, length(?2)) = ?2 COLLATE NOCASE DESC,
                      max(at) DESC
             LIMIT ?4",
        )?;
        let rows = query.query_map(params![workspace, text, other, limit], |row| {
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

    /// Request như lúc bấm gửi, không đọc kết quả đi kèm.
    pub fn history_request(&self, id: i64) -> Result<Option<(Value, Option<String>)>, DbError> {
        let found = self
            .lock()
            .prepare_cached("SELECT request, item FROM history WHERE id = ?1")?
            .query_row([id], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))
            .optional()?;
        found
            .map(|(request, item)| Ok((serde_json::from_str(&request)?, item)))
            .transpose()
    }

    /// Trống khi response không có body.
    pub fn history_body(&self, id: i64) -> Result<Vec<u8>, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT body FROM history_body WHERE history = ?1")?
            .query_row([id], |row| row.get(0))
            .optional()?
            .unwrap_or_default())
    }

    pub fn remove_history(&self, ids: &[i64]) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for id in ids {
            change.execute("DELETE FROM history WHERE id = ?1", [id])?;
        }
        change.commit()?;
        Ok(())
    }

    /// Xóa hết, trừ những dòng đã ghim.
    pub fn clear_history(&self, workspace: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM history WHERE workspace = ?1 AND NOT kept",
            [workspace],
        )?;
        Ok(())
    }

    /// Chỉ giữ `keep` dòng mới nhất không ghim.
    pub fn trim_history(&self, workspace: &str, keep: u32) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM history WHERE workspace = ?1 AND NOT kept AND id NOT IN (
                 SELECT id FROM history WHERE workspace = ?1 AND NOT kept
                 ORDER BY id DESC LIMIT ?2)",
            params![workspace, keep],
        )?;
        Ok(())
    }

    pub fn keep_history(&self, id: i64, kept: bool) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE history SET kept = ?2 WHERE id = ?1",
            params![id, kept],
        )?;
        Ok(())
    }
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
