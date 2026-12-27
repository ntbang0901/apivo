//! Nội dung theo mã băm của chính nó. Nhỏ thì nằm trong DB, từ 64 KB thì ra file, ghi một lần rồi
//! không sửa.

use std::{
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use super::Tx;
use crate::{door::error::Trouble, random};

const INLINE: usize = 64 * 1024;

pub struct Blobs {
    dir: PathBuf,
}

impl Blobs {
    pub fn open(data: &Path) -> Result<Self, Trouble> {
        let dir = data.join("blobs");
        super::open::private_dir(&dir.join("tmp"))?;
        Ok(Self { dir })
    }

    pub fn path(&self, hash: &str) -> PathBuf {
        self.dir.join(hash.get(..2).unwrap_or("xx")).join(hash)
    }

    /// Chỗ ghi dở. Đổi tên vào chỗ thật bằng [`Blobs::adopt`], trong luồng ghi.
    pub fn draft(&self) -> Result<PathBuf, Trouble> {
        Ok(self.dir.join("tmp").join(random::hex_id::<16>()?))
    }

    pub fn put(&self, tx: &Tx, bytes: &[u8]) -> Result<String, Trouble> {
        let hash = random::hex(&Sha256::digest(bytes));
        let inline = (bytes.len() < INLINE).then_some(bytes);
        if inline.is_none() && !self.path(&hash).exists() {
            let draft = self.draft()?;
            let mut file = File::create(&draft)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            self.place(&draft, &hash)?;
        }
        self.row(tx, &hash, bytes.len(), inline)?;
        Ok(hash)
    }

    /// Nhận một file đã ghi xong và đã `fsync` ở chỗ [`Blobs::draft`].
    pub fn adopt(&self, tx: &Tx, draft: &Path, hash: &str, size: usize) -> Result<(), Trouble> {
        self.place(draft, hash)?;
        self.row(tx, hash, size, None)
    }

    fn place(&self, draft: &Path, hash: &str) -> Result<(), Trouble> {
        let target = self.path(hash);
        let folder = target.parent().unwrap_or(&self.dir);
        super::open::private_dir(folder)?;
        fs::rename(draft, &target)?;
        File::open(folder)?.sync_all()?;
        Ok(())
    }

    fn row(&self, tx: &Tx, hash: &str, size: usize, data: Option<&[u8]>) -> Result<(), Trouble> {
        tx.db
            .prepare_cached(
                "INSERT OR IGNORE INTO blob (hash, size, data, at) VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(params![hash, size as i64, data, tx.now])?;
        Ok(())
    }

    /// Trống khi không có nội dung nào mang mã đó.
    pub fn get(&self, db: &Connection, hash: &str) -> Result<Option<Vec<u8>>, Trouble> {
        let row: Option<Option<Vec<u8>>> = db
            .prepare_cached("SELECT data FROM blob WHERE hash = ?1")?
            .query_row([hash], |row| row.get(0))
            .optional()?;
        Ok(match row {
            Some(Some(data)) => Some(data),
            Some(None) => Some(fs::read(self.path(hash))?),
            None => None,
        })
    }

    /// File không còn dòng nào trong DB và đã cũ: nội dung ghi dở, hay đợt ghi bị quay lui.
    pub fn orphans(&self, db: &Connection, older: std::time::SystemTime) -> Result<usize, Trouble> {
        let mut removed = 0;
        for folder in fs::read_dir(&self.dir)? {
            let folder = folder?.path();
            let drafts = folder.ends_with("tmp");
            for file in fs::read_dir(&folder)? {
                let file = file?;
                if file.metadata()?.modified()? > older {
                    continue;
                }
                let name = file.file_name().to_string_lossy().into_owned();
                let known = !drafts
                    && db
                        .prepare_cached("SELECT 1 FROM blob WHERE hash = ?1")?
                        .exists([&name])?;
                if !known {
                    fs::remove_file(file.path())?;
                    removed += 1;
                }
            }
        }
        Ok(removed)
    }
}
