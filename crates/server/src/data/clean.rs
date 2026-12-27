//! Quên những thứ đã quá hạn giữ. Chia từng đợt nhỏ để không chặn người đang đẩy.

use std::{
    fs::File,
    time::{Duration, SystemTime},
};

use rusqlite::{OptionalExtension, params};

use super::{Store, Tx};
use crate::{clock::DAY, door::error::Trouble};

const ROWS: i64 = 500;
/// Phiên và khóa đã hết hạn hay bị thu còn được giữ lại để xem thêm chừng này ngày.
const DEAD_KEYS: i64 = 30;

/// Hạn giữ, tính bằng ngày.
#[derive(Clone, Copy, Debug)]
pub struct Keep {
    pub history: i64,
    pub audit: i64,
}

/// Dòng ghi số thứ tự đầu mỗi ngày, để về sau biết mốc dọn.
pub fn mark_day(tx: &Tx) -> Result<(), Trouble> {
    tx.db
        .prepare_cached("INSERT OR IGNORE INTO day (day, seq) SELECT ?1, seq FROM meta")?
        .execute([tx.now / DAY])?;
    Ok(())
}

pub async fn clean(store: &Store, keep: Keep) -> Result<(), Trouble> {
    let before = store
        .writer
        .run(move |tx| raise_floor(tx, keep.history))
        .await?;
    for step in FORGETTING {
        while store.writer.run(move |tx| step(tx, before)).await? > 0 {}
    }
    let removed = store
        .writer
        .run(move |tx| due_workspaces(tx, keep.history))
        .await?;
    for workspace in removed {
        store
            .writer
            .run(move |tx| forget_workspace(tx, &workspace))
            .await?;
    }
    store
        .writer
        .run(move |tx| forget_keys(tx, keep.audit))
        .await?;
    forget_blobs(store).await
}

/// Một đợt quên, trả về số dòng vừa xóa.
type Forgetting = fn(&Tx, i64) -> Result<usize, Trouble>;

/// Thứ tự có ý nghĩa: câu trả lời cũ trước, rồi phần tử, rồi bản cũ của thứ đã quên.
const FORGETTING: [Forgetting; 4] = [
    forget_questions,
    forget_items,
    forget_versions,
    forget_marks,
];

/// Quên ngay mọi thứ trước số `before`, không đợi hết hạn giữ. Cho bài thử của crate khác, nơi việc
/// dọn phải xảy ra đúng lúc bài thử muốn.
#[cfg(feature = "testing")]
pub fn forget_before(tx: &Tx, before: i64) -> Result<(), Trouble> {
    tx.db
        .execute("UPDATE meta SET floor = max(floor, ?1)", [before])?;
    for step in FORGETTING {
        while step(tx, before)? > 0 {}
    }
    Ok(())
}

/// Nâng mốc trước khi xóa: máy nào kéo giữa hai đợt đều phải thấy mốc mới và kéo lại từ đầu.
fn raise_floor(tx: &Tx, history: i64) -> Result<i64, Trouble> {
    mark_day(tx)?;
    let cutoff = tx.now / DAY - history;
    let before: Option<i64> = tx
        .db
        .query_row(
            "SELECT seq FROM day WHERE day > ?1 ORDER BY day LIMIT 1",
            [cutoff],
            |row| row.get(0),
        )
        .optional()?;
    let before = before.unwrap_or(0);
    tx.db
        .execute("UPDATE meta SET floor = max(floor, ?1)", [before])?;
    Ok(before)
}

fn forget_questions(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    Ok(tx.db.execute(
        "DELETE FROM question WHERE (workspace, id) IN (
             SELECT workspace, id FROM question WHERE settled_at IS NOT NULL AND seq <= ?1 LIMIT ?2)",
        params![before, ROWS],
    )?)
}

/// Quên phần tử đã xóa. Phần tử còn câu hỏi thì chưa quên, phần tử ngoài cùng còn thứ trỏ tới cũng vậy.
fn forget_items(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    let gone: Vec<(String, String)> = tx
        .db
        .prepare(
            "SELECT workspace, id FROM item i WHERE deleted = 1 AND seq <= ?1
               AND NOT EXISTS (SELECT 1 FROM question q WHERE q.workspace = i.workspace AND q.item = i.id)
               AND (root <> id OR NOT EXISTS (
                   SELECT 1 FROM item c WHERE c.workspace = i.workspace AND c.root = i.id AND c.id <> i.id))
             LIMIT ?2",
        )?
        .query_map(params![before, ROWS], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (workspace, id) in &gone {
        tx.db
            .prepare_cached("DELETE FROM item WHERE workspace = ?1 AND id = ?2")?
            .execute([workspace, id])?;
        // Quên phần tử thì quên quyền riêng của nó, kẻo quyền đó áp vào phần tử tạo lại cùng ID.
        tx.db
            .prepare_cached(
                "DELETE FROM role_grant WHERE scope = 'root' AND place = ?1 AND root = ?2",
            )?
            .execute([workspace, id])?;
    }
    Ok(gone.len())
}

/// Mỗi phần tử giữ lại bản cuối trước mốc; phần tử đã quên thì bỏ hết. Bản có ghim thì không đụng.
fn forget_versions(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    Ok(tx.db.execute(
        "DELETE FROM item_version WHERE (workspace, seq) IN (
             SELECT workspace, seq FROM item_version v
             WHERE (NOT EXISTS (SELECT 1 FROM item i WHERE i.workspace = v.workspace AND i.id = v.item)
                    OR (v.seq <= ?1 AND EXISTS (
                        SELECT 1 FROM item_version n WHERE n.workspace = v.workspace AND n.item = v.item
                          AND n.seq > v.seq AND n.seq <= ?1)))
               AND NOT EXISTS (SELECT 1 FROM version_pin p WHERE p.workspace = v.workspace AND p.seq = v.seq)
             LIMIT ?2)",
        params![before, ROWS],
    )?)
}

fn forget_marks(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    let left = tx.db.execute(
        "DELETE FROM item_left WHERE (workspace, item, root) IN (
             SELECT workspace, item, root FROM item_left l
             WHERE seq <= ?1 OR NOT EXISTS (SELECT 1 FROM item i WHERE i.workspace = l.workspace AND i.id = l.item)
             LIMIT ?2)",
        params![before, ROWS],
    )?;
    let answers = tx.db.execute(
        "DELETE FROM push WHERE (workspace, account, id) IN (
             SELECT workspace, account, id FROM push WHERE seq <= ?1 LIMIT ?2)",
        params![before, ROWS],
    )?;
    Ok(left + answers)
}

fn due_workspaces(tx: &Tx, history: i64) -> Result<Vec<String>, Trouble> {
    let ids = tx
        .db
        .prepare("SELECT id FROM workspace WHERE removed_at < ?1")?
        .query_map([tx.now - history * DAY], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

fn forget_workspace(tx: &Tx, workspace: &str) -> Result<(), Trouble> {
    for table in [
        "item_version",
        "version_pin",
        "item_left",
        "push",
        "question",
        "blob_use",
        "secret_box",
        "secret",
        "private_doc",
        "item",
    ] {
        tx.db.execute(
            &format!("DELETE FROM {table} WHERE workspace = ?1"),
            [workspace],
        )?;
    }
    tx.db.execute(
        "DELETE FROM role_grant WHERE scope IN ('workspace', 'root') AND place = ?1",
        [workspace],
    )?;
    tx.db
        .execute("DELETE FROM workspace WHERE id = ?1", [workspace])?;
    Ok(())
}

fn forget_keys(tx: &Tx, audit: i64) -> Result<(), Trouble> {
    tx.db.execute(
        "DELETE FROM credential WHERE expires_at < ?1 OR revoked_at < ?1",
        [tx.now - DEAD_KEYS * DAY],
    )?;
    tx.db
        .execute("DELETE FROM audit WHERE at < ?1", [tx.now - audit * DAY])?;
    Ok(())
}

/// Xóa nội dung không còn ai nhắc tới. Bản sao lưu đang chép dở giữ `backup.lock`, vì nó còn cần đúng
/// những file đó.
async fn forget_blobs(store: &Store) -> Result<(), Trouble> {
    let lock = File::create(store.dir.join("backup.lock"))?;
    if lock.try_lock().is_err() {
        return Ok(());
    }
    loop {
        let files = store.writer.run(drop_unused_blobs).await?;
        if files.is_empty() {
            break;
        }
        // Xóa file trong luồng ghi, sau khi dòng đã mất hẳn: không đợt đẩy nào chen vào giữa được.
        let blobs = store.blobs.clone();
        store
            .writer
            .run(move |tx| {
                for hash in files.iter().flatten() {
                    if blobs.get(tx.db, hash)?.is_none() {
                        let _ = std::fs::remove_file(blobs.path(hash));
                    }
                }
                Ok(())
            })
            .await?;
    }
    let blobs = store.blobs.clone();
    let older = SystemTime::now() - Duration::from_secs(DAY as u64 / 1000);
    store
        .writer
        .run(move |tx| blobs.orphans(tx.db, older).map(drop))
        .await
}

/// Mỗi dòng đã xóa cho một phần tử trong danh sách; có mã băm là còn file phải xóa.
fn drop_unused_blobs(tx: &Tx) -> Result<Vec<Option<String>>, Trouble> {
    let rows = tx
        .db
        .prepare(
            "DELETE FROM blob WHERE hash IN (
                 SELECT hash FROM blob b WHERE at < ?1
                   AND NOT EXISTS (SELECT 1 FROM item i WHERE i.blob = b.hash)
                   AND NOT EXISTS (SELECT 1 FROM item_version v WHERE v.blob = b.hash)
                   AND NOT EXISTS (SELECT 1 FROM blob_use u WHERE u.hash = b.hash)
                 LIMIT ?2)
             RETURNING hash, data IS NULL",
        )?
        .query_map(params![tx.now - DAY, ROWS], |row| {
            let in_file: bool = row.get(1)?;
            Ok(if in_file { Some(row.get(0)?) } else { None })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}
