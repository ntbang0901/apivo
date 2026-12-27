//! Kết quả quét bí mật của máy này, gom theo giá trị trên mọi workspace.

use rusqlite::{Transaction, params};

use crate::{Db, DbError, now};

const NEW: &str = "new";
const STORED: &str = "stored";
const IGNORED: &str = "ignored";

/// Một chỗ lần quét vừa thấy, kèm những gì cần biết về giá trị ở đó.
#[derive(Clone, Debug, Default)]
pub struct ScanSeen {
    pub value: String,
    pub rule: String,
    pub label: String,
    pub confidence: String,
    pub masked: String,
    pub place: ScanPlaceRow,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanPlaceRow {
    pub workspace: String,
    pub item: String,
    pub pointer: String,
    pub start: u32,
    pub stop: u32,
    pub name: String,
    pub field: String,
    pub ignored: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanValueRow {
    pub key: String,
    pub status: String,
    pub reason: String,
    pub rule: String,
    pub label: String,
    pub confidence: String,
    pub masked: String,
    pub committed: bool,
    pub first_seen: i64,
    pub last_seen: i64,
    pub places: u32,
    /// Số chỗ đã được nói là không phải bí mật.
    pub ignored: u32,
    pub workspaces: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanRunRow {
    pub workspace: String,
    pub at: i64,
    pub items: u32,
    pub places: u32,
}

impl Db {
    /// Thay kết quả cũ của workspace bằng kết quả của lần quét vừa xong. Giá trị đã cất mà còn thấy
    /// thì thành mới lại.
    pub fn record_scan(
        &self,
        workspace: &str,
        items: u32,
        seen: &[ScanSeen],
    ) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        let at = now();
        change.execute("DELETE FROM scan_place WHERE workspace = ?1", [workspace])?;
        for one in seen {
            upsert_value(&change, one, at)?;
            insert_place(&change, workspace, &one.value, &one.place)?;
        }
        change.execute(
            "INSERT OR REPLACE INTO scan_run (workspace, at, items, places) VALUES (?1, ?2, ?3, ?4)",
            params![workspace, at, items, u32::try_from(seen.len()).unwrap_or(u32::MAX)],
        )?;
        drop_vanished(&change)?;
        change.commit()?;
        Ok(())
    }

    /// Bỏ kết quả của những workspace không nằm trong `workspaces`, để chúng không đứng mãi ở việc
    /// cần xử lý sau khi bị gỡ khỏi máy.
    pub fn keep_scan_workspaces(&self, workspaces: &[String]) -> Result<(), DbError> {
        let kept = serde_json::to_string(workspaces)?;
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for table in ["scan_place", "scan_run"] {
            change.execute(
                &format!(
                    "DELETE FROM {table} WHERE workspace NOT IN (SELECT value FROM json_each(?1))"
                ),
                [&kept],
            )?;
        }
        drop_vanished(&change)?;
        change.commit()?;
        Ok(())
    }

    pub fn scan_values(&self) -> Result<Vec<ScanValueRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT v.key, v.status, v.reason, v.rule, v.label, v.confidence, v.masked,
                    v.committed, v.first_seen, v.last_seen, count(p.item),
                    coalesce(sum(p.ignored), 0), group_concat(DISTINCT p.workspace)
             FROM scan_value v LEFT JOIN scan_place p ON p.value = v.key
             GROUP BY v.key ORDER BY v.first_seen DESC, v.key",
        )?;
        let rows = query.query_map([], |row| {
            let workspaces: Option<String> = row.get(12)?;
            Ok(ScanValueRow {
                key: row.get(0)?,
                status: row.get(1)?,
                reason: row.get(2)?,
                rule: row.get(3)?,
                label: row.get(4)?,
                confidence: row.get(5)?,
                masked: row.get(6)?,
                committed: row.get(7)?,
                first_seen: row.get(8)?,
                last_seen: row.get(9)?,
                places: row.get(10)?,
                ignored: row.get(11)?,
                workspaces: workspaces
                    .map(|ids| ids.split(',').map(str::to_owned).collect())
                    .unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn scan_places(&self, value: &str) -> Result<Vec<ScanPlaceRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT workspace, item, pointer, start, stop, name, field, ignored FROM scan_place
             WHERE value = ?1 ORDER BY workspace, name, item, pointer, start",
        )?;
        let rows = query.query_map([value], |row| {
            Ok(ScanPlaceRow {
                workspace: row.get(0)?,
                item: row.get(1)?,
                pointer: row.get(2)?,
                start: row.get(3)?,
                stop: row.get(4)?,
                name: row.get(5)?,
                field: row.get(6)?,
                ignored: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn scan_runs(&self) -> Result<Vec<ScanRunRow>, DbError> {
        let connection = self.lock();
        let mut query =
            connection.prepare_cached("SELECT workspace, at, items, places FROM scan_run")?;
        let rows = query.query_map([], |row| {
            Ok(ScanRunRow {
                workspace: row.get(0)?,
                at: row.get(1)?,
                items: row.get(2)?,
                places: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set_scan_status(
        &self,
        values: &[String],
        status: &str,
        reason: &str,
    ) -> Result<(), DbError> {
        let connection = self.lock();
        for value in values {
            connection.execute(
                "UPDATE scan_value SET status = ?2, reason = ?3 WHERE key = ?1",
                params![value, status, reason],
            )?;
        }
        Ok(())
    }

    pub fn set_scan_ignored(
        &self,
        workspace: &str,
        values: &[String],
        ignored: bool,
    ) -> Result<(), DbError> {
        let connection = self.lock();
        for value in values {
            connection.execute(
                "UPDATE scan_place SET ignored = ?3 WHERE workspace = ?1 AND value = ?2",
                params![workspace, value, ignored],
            )?;
        }
        Ok(())
    }

    /// Các giá trị vừa được cất khỏi workspace, trừ những chỗ `left` chưa thay được (phần tử và
    /// địa chỉ ô). Trả về những chỗ đã bỏ, để hoàn tác thì đưa lại.
    pub fn store_scan_values(
        &self,
        workspace: &str,
        values: &[String],
        left: &[(String, String)],
    ) -> Result<Vec<(String, ScanPlaceRow)>, DbError> {
        let mut taken = vec![];
        for value in values {
            let places = self.scan_places(value)?;
            let gone = places.into_iter().filter(|place| {
                place.workspace == workspace
                    && !left
                        .iter()
                        .any(|(item, pointer)| *item == place.item && *pointer == place.pointer)
            });
            taken.extend(gone.map(|place| (value.clone(), place)));
        }
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for (value, place) in &taken {
            change.execute(
                "DELETE FROM scan_place
                 WHERE workspace = ?1 AND item = ?2 AND pointer = ?3 AND start = ?4",
                params![workspace, place.item, place.pointer, place.start],
            )?;
            change.execute(
                "UPDATE scan_value SET status = ?2 WHERE key = ?1
                 AND NOT EXISTS (SELECT 1 FROM scan_place WHERE value = ?1)",
                [value, STORED],
            )?;
        }
        change.commit()?;
        Ok(taken)
    }

    /// Hoàn tác việc cất: các chỗ cũ lại đang viết giá trị.
    pub fn restore_scan_places(&self, places: &[(String, ScanPlaceRow)]) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for (value, place) in places {
            insert_place(&change, &place.workspace, value, place)?;
            change.execute(
                "UPDATE scan_value SET status = ?2 WHERE key = ?1 AND status = ?3",
                [value, NEW, STORED],
            )?;
        }
        change.commit()?;
        Ok(())
    }

    /// Giá trị này từng được commit.
    pub fn mark_scan_committed(&self, seen: &ScanSeen) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO scan_value
             (key, status, rule, label, confidence, masked, committed, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)
             ON CONFLICT (key) DO UPDATE SET committed = 1",
            params![
                seen.value,
                NEW,
                seen.rule,
                seen.label,
                seen.confidence,
                seen.masked,
                now()
            ],
        )?;
        Ok(())
    }
}

/// Sửa tay xong thì không còn gì để nhắc. Những gì đã xử lý thì giữ để còn xem lại, trừ thứ không
/// phải bí mật.
fn drop_vanished(change: &Transaction<'_>) -> Result<(), DbError> {
    change.execute(
        "DELETE FROM scan_value WHERE status IN (?1, ?2) AND committed = 0
         AND NOT EXISTS (SELECT 1 FROM scan_place WHERE value = scan_value.key)",
        [NEW, IGNORED],
    )?;
    Ok(())
}

fn insert_place(
    change: &Transaction<'_>,
    workspace: &str,
    value: &str,
    place: &ScanPlaceRow,
) -> Result<(), DbError> {
    change.execute(
        "INSERT OR REPLACE INTO scan_place
         (workspace, value, item, pointer, start, stop, name, field, ignored)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            workspace,
            value,
            place.item,
            place.pointer,
            place.start,
            place.stop,
            place.name,
            place.field,
            place.ignored
        ],
    )?;
    Ok(())
}

fn upsert_value(change: &Transaction<'_>, seen: &ScanSeen, at: i64) -> Result<(), DbError> {
    change.execute(
        "INSERT INTO scan_value
         (key, status, rule, label, confidence, masked, first_seen, last_seen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
         ON CONFLICT (key) DO UPDATE SET
             rule = ?3, label = ?4, confidence = ?5, masked = ?6, last_seen = ?7,
             status = iif(status = ?8 AND NOT ?9, ?2, status)",
        params![
            seen.value,
            NEW,
            seen.rule,
            seen.label,
            seen.confidence,
            seen.masked,
            at,
            STORED,
            seen.place.ignored
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
