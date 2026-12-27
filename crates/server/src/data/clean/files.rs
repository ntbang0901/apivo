//! Dọn nội dung và file đính kèm không còn ai nhắc tới.

use std::{
    fs::File,
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime},
};

use rusqlite::params;

use super::ROWS;
use crate::{
    clock::DAY,
    data::{Store, Tx},
    door::error::Trouble,
};

/// Collection từng nằm trong một collection khác mà sắp bị quên thì để lại file cho collection đó: thứ
/// từng ở trong nó có thể đã ra ngoài và còn dùng.
pub(super) fn hand_over(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    Ok(tx.db.execute(
        "UPDATE OR IGNORE blob_use SET root = (
             SELECT root FROM item i WHERE i.workspace = blob_use.workspace AND i.id = blob_use.root)
         WHERE EXISTS (
             SELECT 1 FROM item i WHERE i.workspace = blob_use.workspace AND i.id = blob_use.root
               AND i.deleted = 1 AND i.seq <= ?1 AND i.root <> i.id)",
        [before],
    )?)
}

pub(super) fn forget_uses(tx: &Tx, _: i64) -> Result<usize, Trouble> {
    Ok(tx.db.execute(
        "DELETE FROM blob_use WHERE (hash, workspace, root) IN (
             SELECT hash, workspace, root FROM blob_use u WHERE NOT EXISTS (
                 SELECT 1 FROM item i WHERE i.workspace = u.workspace AND i.id = u.root)
             LIMIT ?1)",
        [ROWS],
    )?)
}

/// Bản sao lưu đang chép dở giữ `backup.lock`, vì nó còn cần đúng những file sắp xóa.
pub(super) async fn sweep(store: &Store) -> Result<(), Trouble> {
    let lock = File::create(store.dir.join("backup.lock"))?;
    if lock.try_lock().is_err() {
        return Ok(());
    }
    loop {
        let files = store.writer.run(drop_unused).await?;
        if files.is_empty() {
            break;
        }
        let blobs = store.blobs.clone();
        let files = files.iter().flatten().map(|hash| blobs.path(hash));
        drop_unknown(store, files.collect()).await?;
    }
    let blobs = store.blobs.clone();
    let older = SystemTime::now() - Duration::from_secs(DAY as u64 / 1000);
    let old = tokio::task::spawn_blocking(move || blobs.older_than(older))
        .await
        .unwrap_or_else(|_| Err(Trouble::Internal("việc tìm file cũ bị panic".into())))?;
    for some in old.chunks(ROWS as usize) {
        drop_unknown(store, some.to_vec()).await?;
    }
    Ok(())
}

/// Xóa những file không có dòng nào trong DB. Làm trong luồng ghi, nên không đợt đẩy nào chen vào giữa
/// lúc hỏi và lúc xóa.
async fn drop_unknown(store: &Store, files: Vec<PathBuf>) -> Result<(), Trouble> {
    let blobs = Arc::clone(&store.blobs);
    store
        .writer
        .run(move |tx| {
            for file in &files {
                if !blobs.is_known(tx.db, file)? {
                    // Không xóa được thì lần dọn sau thử lại.
                    let _ = std::fs::remove_file(file);
                }
            }
            Ok(())
        })
        .await
}

/// Mỗi dòng đã xóa cho một phần tử trong danh sách; có mã băm là còn file phải xóa.
fn drop_unused(tx: &Tx) -> Result<Vec<Option<String>>, Trouble> {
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
