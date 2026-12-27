//! Lịch sử thay đổi của từng phần tử trong workspace.

use std::io::{Read, Write};

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use openssl::sha::sha256;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{Db, DbError};

/// Các lần sửa bắt đầu cách nhau chưa tới chừng này được gộp làm một bản.
pub const MERGE_WINDOW: i64 = 2 * 60 * 1000;

/// Điều đã xảy ra với phần tử.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// Bản có sẵn từ trước lần thay đổi đầu tiên mà app thấy.
    Baseline,
    Created,
    Edited,
    Moved,
    Removed,
    Restored,
    Imported,
    /// Nhận từ server.
    Synced,
}

const KINDS: [(ChangeKind, &str); 8] = [
    (ChangeKind::Baseline, "baseline"),
    (ChangeKind::Created, "created"),
    (ChangeKind::Edited, "edited"),
    (ChangeKind::Moved, "moved"),
    (ChangeKind::Removed, "removed"),
    (ChangeKind::Restored, "restored"),
    (ChangeKind::Imported, "imported"),
    (ChangeKind::Synced, "synced"),
];

impl ChangeKind {
    fn name(self) -> &'static str {
        KINDS
            .iter()
            .find(|(kind, _)| *kind == self)
            .map_or("edited", |(_, name)| name)
    }

    fn read(name: &str) -> Self {
        KINDS
            .iter()
            .find(|(_, known)| *known == name)
            .map_or(Self::Edited, |(kind, _)| *kind)
    }
}

/// Một phần tử ngay sau một thay đổi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemVersion {
    pub item: String,
    /// Loại phần tử, như trong file.
    pub kind: String,
    pub name: String,
    pub parent: Option<String>,
    pub action: ChangeKind,
    /// Chữ của file.
    pub text: String,
}

/// Một bản đã lưu, chưa kèm nội dung.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRow {
    /// Tăng dần theo thời gian ghi.
    pub id: i64,
    pub item: String,
    pub kind: String,
    pub name: String,
    pub parent: Option<String>,
    pub action: ChangeKind,
    /// Mili giây từ 1970.
    pub at: i64,
}

const COLUMNS: &str = "id, item, kind, name, parent, action, at";

fn read(row: &Row<'_>) -> rusqlite::Result<ChangeRow> {
    let action: String = row.get(5)?;
    Ok(ChangeRow {
        id: row.get(0)?,
        item: row.get(1)?,
        kind: row.get(2)?,
        name: row.get(3)?,
        parent: row.get(4)?,
        action: ChangeKind::read(&action),
        at: row.get(6)?,
    })
}

fn pack(text: &str) -> Vec<u8> {
    let mut packer = ZlibEncoder::new(vec![], Compression::default());
    // Ghi vào bộ nhớ thì không hỏng được.
    let _ = packer.write_all(text.as_bytes());
    packer.finish().unwrap_or_default()
}

fn unpack(bytes: &[u8]) -> String {
    let mut text = String::new();
    let _ = ZlibDecoder::new(bytes).read_to_string(&mut text);
    text
}

impl Db {
    /// Ghi các bản mới theo thứ tự, rồi bỏ bớt những bản quá `keep` của mỗi phần tử (0 là giữ hết).
    /// Bản giống hệt bản cuối cùng thì không ghi.
    pub fn record_changes(
        &self,
        workspace: &str,
        versions: &[ItemVersion],
        at: i64,
        keep: u32,
    ) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for version in versions {
            record(&change, workspace, version, at)?;
            if keep > 0 {
                change.execute(
                    "DELETE FROM change WHERE workspace = ?1 AND item = ?2 AND id <= (
                        SELECT id FROM change WHERE workspace = ?1 AND item = ?2
                        ORDER BY id DESC LIMIT 1 OFFSET ?3)",
                    params![workspace, version.item, keep],
                )?;
            }
        }
        change.commit()?;
        Ok(())
    }

    /// Bỏ những bản cũ hơn mốc này.
    pub fn prune_changes(&self, workspace: &str, before: i64) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM change WHERE workspace = ?1 AND at < ?2",
            params![workspace, before],
        )?;
        Ok(())
    }

    /// Mọi bản của workspace, cũ đứng trước.
    pub fn changes(&self, workspace: &str) -> Result<Vec<ChangeRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM change WHERE workspace = ?1 ORDER BY id"
        ))?;
        let rows = query.query_map([workspace], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Chữ của file ở bản này.
    pub fn change_text(&self, workspace: &str, id: i64) -> Result<Option<String>, DbError> {
        let body: Option<Vec<u8>> = self
            .lock()
            .query_row(
                "SELECT body FROM change WHERE workspace = ?1 AND id = ?2",
                params![workspace, id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(body.map(|body| unpack(&body)))
    }
}

fn record(
    connection: &Connection,
    workspace: &str,
    version: &ItemVersion,
    at: i64,
) -> Result<(), DbError> {
    let hash = sha256(version.text.as_bytes());
    let last = connection
        .query_row(
            "SELECT id, parent, action, started_at, hash FROM change
             WHERE workspace = ?1 AND item = ?2 ORDER BY id DESC LIMIT 1",
            params![workspace, version.item],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                ))
            },
        )
        .optional()?;
    let mut kind = version.action;
    // Bản "có sẵn" chỉ để khỏi mất một nội dung chưa giữ. Đã giữ rồi thì ghi lại chỉ làm lịch sử
    // trông như quay về bản cũ, ví dụ khi app và dòng lệnh cùng thấy một lần sửa.
    if version.action == ChangeKind::Baseline {
        let held = connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM change WHERE workspace = ?1 AND item = ?2 AND hash = ?3)",
            params![workspace, version.item, hash],
            |row| row.get::<_, bool>(0),
        )?;
        if held {
            return Ok(());
        }
    }
    if let Some((id, parent, action, started, known)) = last {
        let action = ChangeKind::read(&action);
        // Phần tử đã xóa nay lại có: từ thùng rác, từ Git hay được đưa về.
        if action == ChangeKind::Removed && kind == ChangeKind::Created {
            kind = ChangeKind::Restored;
        }
        let is_same = known == hash
            && parent == version.parent
            && (action == ChangeKind::Removed) == (version.action == ChangeKind::Removed);
        if is_same {
            return Ok(());
        }
        let is_burst = action == ChangeKind::Edited
            && version.action == ChangeKind::Edited
            && at - started < MERGE_WINDOW;
        if is_burst {
            connection.execute(
                "UPDATE change SET name = ?2, parent = ?3, at = ?4, hash = ?5, body = ?6 WHERE id = ?1",
                params![id, version.name, version.parent, at, hash, pack(&version.text)],
            )?;
            return Ok(());
        }
    }
    connection.execute(
        "INSERT INTO change (workspace, item, kind, name, parent, action, started_at, at, hash, body)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9)",
        params![
            workspace,
            version.item,
            version.kind,
            version.name,
            version.parent,
            kind.name(),
            at,
            hash,
            pack(&version.text)
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(action: ChangeKind, text: &str) -> ItemVersion {
        ItemVersion {
            item: "a".into(),
            kind: "request".into(),
            name: "Tạo đơn".into(),
            parent: Some("c".into()),
            action,
            text: text.into(),
        }
    }

    fn kept(db: &Db) -> Vec<String> {
        let rows = db.changes("w").unwrap();
        rows.iter()
            .map(|row| db.change_text("w", row.id).unwrap().unwrap())
            .collect()
    }

    #[test]
    fn saves_close_together_become_one_version() {
        let db = Db::in_memory().unwrap();
        let record = |action, text: &str, at| {
            db.record_changes("w", &[version(action, text)], at, 0)
                .unwrap();
        };
        record(ChangeKind::Baseline, "0", 0);
        record(ChangeKind::Edited, "1", 0);
        record(ChangeKind::Edited, "2", 60_000);
        // Loạt tính từ lần sửa đầu, nên sửa liên tục vẫn ra bản mới sau mỗi hai phút.
        record(ChangeKind::Edited, "3", MERGE_WINDOW);
        record(ChangeKind::Edited, "3", MERGE_WINDOW * 5);
        record(ChangeKind::Restored, "1", MERGE_WINDOW * 5);
        record(ChangeKind::Edited, "4", MERGE_WINDOW * 5);
        assert_eq!(kept(&db), ["0", "2", "3", "1", "4"]);
    }

    #[test]
    fn only_the_newest_versions_are_kept() {
        let db = Db::in_memory().unwrap();
        for (at, text) in ["1", "2", "3", "4"].iter().enumerate() {
            let at = at as i64 * MERGE_WINDOW;
            db.record_changes("w", &[version(ChangeKind::Edited, text)], at, 2)
                .unwrap();
        }
        assert_eq!(kept(&db), ["3", "4"]);
        db.prune_changes("w", MERGE_WINDOW * 3).unwrap();
        assert_eq!(kept(&db), ["4"]);
    }

    /// App và dòng lệnh cùng ghi một lần sửa: nơi ghi sau còn cầm bản cũ, không được dựng nó lại.
    #[test]
    fn a_late_baseline_does_not_bring_an_old_state_back() {
        let db = Db::in_memory().unwrap();
        let record = |action, text: &str, at| {
            db.record_changes("w", &[version(action, text)], at, 0)
                .unwrap();
        };
        record(ChangeKind::Created, "1", 0);
        record(ChangeKind::Edited, "2", 10);
        record(ChangeKind::Baseline, "1", 20);
        record(ChangeKind::Edited, "2", 20);
        assert_eq!(kept(&db), ["1", "2"]);
        // File khác mọi bản đã ghi thì đó là thay đổi không ai thấy, phải giữ lại.
        record(ChangeKind::Baseline, "3", 30);
        assert_eq!(kept(&db), ["1", "2", "3"]);
    }
}
