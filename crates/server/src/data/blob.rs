//! Content stored under its own hash. Small content lives in the database, from 64 KB on it goes to
//! a file, written once and never changed.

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

    /// Where a file is written before it is complete. [`Blobs::adopt`] renames it into place, on
    /// the writer thread.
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

    /// Takes a file that is completely written and `fsync`ed at its [`Blobs::draft`] path. A small
    /// one is copied into the database, and the caller removes the draft.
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
            // If power fails before the new folder name is on disk, the file inside is lost too.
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

    /// Empty when no content has that hash.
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

    /// Every file in the content folder that nobody has written to since `moment`, unfinished ones
    /// included.
    pub fn older_than(&self, moment: SystemTime) -> Result<Vec<PathBuf>, Trouble> {
        let mut old = vec![];
        for folder in fs::read_dir(&self.dir)? {
            let folder = folder?;
            // The operating system and users may put other things in here.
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

    /// Whether the database has a row for this file. An unfinished file never does.
    pub fn is_known(&self, db: &Connection, file: &Path) -> Result<bool, Trouble> {
        let name = file.file_name().map(|name| name.to_string_lossy());
        let known = db
            .prepare_cached("SELECT 1 FROM blob WHERE hash = ?1")?
            .exists([name.unwrap_or_default()])?;
        Ok(known)
    }
}
