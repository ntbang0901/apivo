//! Nội dung theo mã băm của chính nó. Nhỏ thì nằm trong DB, từ 64 KB thì ra file, ghi một lần rồi
//! không sửa.

use std::{
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
    time::SystemTime,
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

    /// Nhận một file đã ghi xong và đã `fsync` ở chỗ [`Blobs::draft`]. File nhỏ thì chép vào DB, bản
    /// nháp để người gọi xóa.
    pub fn adopt(&self, tx: &Tx, draft: &Path, hash: &str, size: usize) -> Result<(), Trouble> {
        if size < INLINE {
            return self.row(tx, hash, size, Some(&fs::read(draft)?));
        }
        self.place(draft, hash)?;
        self.row(tx, hash, size, None)
    }

    fn place(&self, draft: &Path, hash: &str) -> Result<(), Trouble> {
        let target = self.path(hash);
        let folder = target.parent().unwrap_or(&self.dir);
        if !folder.exists() {
            super::open::private_dir(folder)?;
            // Mất điện mà tên thư mục mới chưa nằm trên đĩa thì file bên trong cũng mất.
            File::open(&self.dir)?.sync_all()?;
        }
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

    /// Mọi file trong thư mục nội dung chưa ai ghi vào kể từ `moment`, kể cả file ghi dở.
    pub fn older_than(&self, moment: SystemTime) -> Result<Vec<PathBuf>, Trouble> {
        let mut old = vec![];
        for folder in fs::read_dir(&self.dir)? {
            let folder = folder?;
            // Hệ điều hành và người dùng có thể để thứ khác vào đây.
            if !folder.file_type()?.is_dir() {
                continue;
            }
            for file in fs::read_dir(folder.path())? {
                let file = file?;
                if file.metadata()?.modified()? <= moment {
                    old.push(file.path());
                }
            }
        }
        Ok(old)
    }

    /// Có dòng nào trong DB cho file này không. File ghi dở thì không bao giờ có.
    pub fn is_known(&self, db: &Connection, file: &Path) -> Result<bool, Trouble> {
        let name = file.file_name().map(|name| name.to_string_lossy());
        let known = db
            .prepare_cached("SELECT 1 FROM blob WHERE hash = ?1")?
            .exists([name.unwrap_or_default()])?;
        Ok(known)
    }
}
