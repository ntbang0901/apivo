//! Opens a backup the way a restore would, and changes nothing.

use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OpenFlags};
use tempfile::TempDir;
use zip::ZipArchive;

use super::{
    archive::{self, LONGEST_MANIFEST, Listed, MANIFEST, Manifest},
    disk, sealed,
};
use crate::{
    data::open::{self, RUNS_DB, RUNS_STEPS, SERVER_DB, SERVER_STEPS},
    door::error::Trouble,
};

fn damaged(what: impl std::fmt::Display) -> Trouble {
    Trouble::invalid(format!("this backup cannot be trusted: {what}"))
}

/// A backup unpacked into a folder of its own, removed when dropped.
pub struct Unpacked {
    pub manifest: Manifest,
    pub dir: TempDir,
}

/// Unpacks `file` into a new folder under `into` and checks all of it. Blocking.
pub fn unpack(file: &Path, into: &Path) -> Result<Unpacked, Trouble> {
    let source = File::open(file)
        .map_err(|error| Trouble::invalid(format!("could not open {}: {error}", file.display())))?;
    let mut zip = ZipArchive::new(source).map_err(archive::broken)?;
    let manifest = read_manifest(&mut zip)?;
    let mut listed: HashMap<&str, &Listed> = HashMap::new();
    for one in &manifest.files {
        if !archive::is_allowed(&one.name) || listed.insert(&one.name, one).is_some() {
            return Err(damaged(format_args!("it lists {:?}", one.name)));
        }
    }
    for needed in [SERVER_DB, RUNS_DB, crate::config::FILE] {
        if !listed.contains_key(needed) {
            return Err(damaged(format_args!("{needed} is not in it")));
        }
    }
    let present = zip
        .file_names()
        .map(|name| name.map(|name| name.into_owned()))
        .collect::<Result<HashSet<String>, _>>()
        .map_err(archive::broken)?;
    if let Some(extra) = present
        .iter()
        .find(|name| *name != MANIFEST && !listed.contains_key(name.as_str()))
    {
        return Err(damaged(format_args!(
            "it holds {extra:?}, which nothing lists"
        )));
    }
    let total = listed
        .values()
        .fold(0u64, |sum, one| sum.saturating_add(one.size));
    if disk::space(into).is_some_and(|space| space.free < total) {
        return Err(Trouble::conflict(&format!(
            "not enough room in {} to open this backup: {} MB needed",
            into.display(),
            (total >> 20) + 1,
        )));
    }
    let dir = tempfile::Builder::new()
        .prefix(".apivo-unpack-")
        .tempdir_in(into)
        .map_err(|error| {
            Trouble::invalid(format!("could not write in {}: {error}", into.display()))
        })?;
    for one in &manifest.files {
        let mut entry = zip
            .by_name(&one.name)
            .map_err(|_| damaged(format_args!("{} is missing", one.name)))?;
        let target = dir.path().join(&one.name);
        if let Some(folder) = target.parent() {
            open::private_dir(folder)?;
        }
        let mut out = private_new(&target)?;
        // One byte more than listed is enough to tell, however large the entry claims to be.
        let mut limited = (&mut entry).take(one.size.saturating_add(1));
        let (size, sha256) = archive::copy(&mut limited, &mut out)
            .map_err(|error| damaged(format_args!("{}: {error}", one.name)))?;
        let fits = size == one.size && sha256 == one.sha256;
        if !fits || archive::blob_hash(&one.name).is_some_and(|hash| hash != sha256) {
            return Err(damaged(format_args!(
                "{} does not match its checksum",
                one.name
            )));
        }
        out.sync_all()?;
    }
    verify(dir.path(), &manifest)?;
    Ok(Unpacked { manifest, dir })
}

fn private_new(path: &Path) -> Result<File, Trouble> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    Ok(options.open(path)?)
}

fn read_manifest(zip: &mut ZipArchive<File>) -> Result<Manifest, Trouble> {
    let entry = zip
        .by_name(MANIFEST)
        .map_err(|_| damaged("it has no manifest"))?;
    let mut text = vec![];
    entry
        .take(LONGEST_MANIFEST)
        .read_to_end(&mut text)
        .map_err(|_| damaged("its manifest cannot be read"))?;
    let manifest: Manifest =
        serde_json::from_slice(&text).map_err(|_| damaged("its manifest cannot be read"))?;
    let newer = manifest.format > archive::FORMAT
        || manifest.schema as usize > SERVER_STEPS.len()
        || manifest.runs_schema as usize > RUNS_STEPS.len();
    if newer {
        return Err(Trouble::conflict(&format!(
            "apivo-server {} made this backup; install that version or a newer one to open it",
            manifest.version
        )));
    }
    Ok(manifest)
}

/// Both databases are sound, and every stored file they refer to is there.
fn verify(dir: &Path, manifest: &Manifest) -> Result<(), Trouble> {
    for (name, schema) in [
        (SERVER_DB, manifest.schema),
        (RUNS_DB, manifest.runs_schema),
    ] {
        let db = Connection::open_with_flags(dir.join(name), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let sound: String = db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|error| damaged(format_args!("{name}: {error}")))?;
        if sound != "ok" {
            return Err(damaged(format_args!("{name} is corrupted: {sound}")));
        }
        if db.prepare("PRAGMA foreign_key_check")?.exists([])? {
            return Err(damaged(format_args!(
                "{name} refers to rows it does not hold"
            )));
        }
        let version: u32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version != schema {
            return Err(damaged(format_args!(
                "{name} is not the version the manifest says"
            )));
        }
    }
    let db = Connection::open_with_flags(dir.join(SERVER_DB), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut query = db.prepare("SELECT hash FROM blob WHERE data IS NULL")?;
    for hash in query.query_map([], |r| r.get::<_, String>(0))? {
        let hash = hash?;
        if !dir.join(archive::blob_name(&hash)).is_file() {
            return Err(damaged(format_args!("the stored file {hash} is missing")));
        }
    }
    Ok(())
}

/// Where to unpack a backup for a moment: the folder `path` is in, or will be, when it can be
/// written. The system's temporary folder comes last, because in a container it is memory.
pub fn room_near(path: &Path) -> PathBuf {
    let folder = path.ancestors().skip(1).find(|folder| folder.is_dir());
    let folder = folder.unwrap_or(Path::new("."));
    match tempfile::Builder::new().tempdir_in(folder) {
        Ok(_) => folder.to_owned(),
        Err(_) => std::env::temp_dir(),
    }
}

/// Checks `file`. With a code, also opens the sealed keys.
pub fn check(file: &Path, code: Option<&str>) -> Result<Manifest, Trouble> {
    let unpacked = unpack(file, &room_near(file))?;
    if let Some(code) = code {
        let path = unpacked.dir.path().join(sealed::FILE);
        let bytes = fs::read(path).map_err(|_| {
            Trouble::invalid("this backup holds no sealed keys, so there is no code to try")
        })?;
        sealed::read(&bytes, code)?;
    }
    Ok(unpacked.manifest)
}
