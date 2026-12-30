//! The inside of a backup file: a zip with a `manifest.json` naming every other file, its size and
//! its SHA-256.

use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{door::error::Trouble, random};

pub const FORMAT: u32 = 1;
pub const MANIFEST: &str = "manifest.json";
pub const EXTENSION: &str = "apivobackup";
/// A manifest of a few hundred thousand files is still far under this.
pub const LONGEST_MANIFEST: u64 = 64 << 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: u32,
    /// The server's own ID.
    pub server: String,
    /// The version of `apivo-server` that made it.
    pub version: String,
    /// `user_version` of `server.db` and of `runs.db`.
    pub schema: u32,
    pub runs_schema: u32,
    pub seq: i64,
    /// Milliseconds since 1970.
    pub at: i64,
    pub files: Vec<Listed>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Listed {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// Only these names may be in a backup, so nothing in it can be written outside the folder it is
/// unpacked into.
pub fn is_allowed(name: &str) -> bool {
    let fixed = [
        "server.db",
        "runs.db",
        "server.yaml",
        "key.sealed",
        "tls/cert.pem",
    ];
    fixed.contains(&name) || blob_hash(name).is_some()
}

/// The hash of `blobs/ab/ab12…`.
pub fn blob_hash(name: &str) -> Option<&str> {
    let (folder, hash) = name.strip_prefix("blobs/")?.split_once('/')?;
    let is_hash = hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (is_hash && hash.get(..2) == Some(folder)).then_some(hash)
}

pub fn blob_name(hash: &str) -> String {
    format!("blobs/{}/{hash}", hash.get(..2).unwrap_or("xx"))
}

/// Copies `from` to `to`, returning the size and SHA-256 of what was copied.
pub fn copy(from: &mut impl Read, to: &mut impl Write) -> io::Result<(u64, String)> {
    let (mut size, mut digest) = (0, Sha256::new());
    let mut piece = vec![0; 256 * 1024];
    loop {
        let read = from.read(&mut piece)?;
        if read == 0 {
            return Ok((size, random::hex(&digest.finalize())));
        }
        let part = piece.get(..read).unwrap_or_default();
        digest.update(part);
        to.write_all(part)?;
        size += read as u64;
    }
}

/// Writes a backup zip, keeping the list its manifest is made from.
pub struct Packing {
    zip: ZipWriter<File>,
    files: Vec<Listed>,
}

impl Packing {
    pub fn new(file: File) -> Self {
        Self {
            zip: ZipWriter::new(file),
            files: vec![],
        }
    }

    fn options(size: u64) -> SimpleFileOptions {
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(1))
            .unix_permissions(0o600)
            .large_file(size >= u64::from(u32::MAX))
    }

    /// Adds the file at `path` and returns its SHA-256.
    pub fn add(&mut self, name: &str, path: &Path) -> Result<String, Trouble> {
        let mut from = File::open(path)?;
        let options = Self::options(from.metadata()?.len());
        self.zip.start_file(name, options).map_err(broken)?;
        let (size, sha256) = copy(&mut from, &mut self.zip)?;
        self.files.push(Listed {
            name: name.into(),
            size,
            sha256: sha256.clone(),
        });
        Ok(sha256)
    }

    /// Writes the manifest last and returns the file, not yet synced to disk.
    pub fn finish(mut self, mut manifest: Manifest) -> Result<(File, usize), Trouble> {
        manifest.files = self.files;
        let text = serde_json::to_vec_pretty(&manifest)?;
        self.zip
            .start_file(MANIFEST, Self::options(text.len() as u64))
            .map_err(broken)?;
        self.zip.write_all(&text)?;
        let file = self.zip.finish().map_err(broken)?;
        Ok((file, manifest.files.len()))
    }
}

pub fn broken(error: zip::result::ZipError) -> Trouble {
    Trouble::invalid(format!(
        "the backup file cannot be read or written: {error}"
    ))
}
