//! Makes a backup of a data folder, whether or not a server has it open. It either holds everything
//! the database refers to or is not made at all.

use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use rusqlite::{Connection, OpenFlags};

use super::{
    archive::{self, EXTENSION, Manifest, Packing},
    disk, sealed,
};
use crate::{
    clock::utc,
    data::open::{self, RUNS_DB, SERVER_DB},
    door::error::Trouble,
    random,
};

/// How long to wait for another backup, or the daily cleanup, to let go.
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub struct Made {
    pub path: PathBuf,
    pub bytes: u64,
    pub files: usize,
    /// Whether the server's keys are in it, wrapped with the recovery code.
    pub sealed: bool,
}

/// Held while copying: the daily cleanup asks for the same lock before removing any file.
pub struct Turn(#[expect(dead_code, reason = "held for its lock")] File);

impl Turn {
    pub fn take(data: &Path, wait: Duration) -> Result<Self, Trouble> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(data.join("backup.lock"))?;
        let until = Instant::now() + wait;
        while file.try_lock().is_err() {
            if Instant::now() >= until {
                return Err(Trouble::conflict(
                    "another backup or the daily cleanup is running; try again in a few minutes",
                ));
            }
            thread::sleep(Duration::from_millis(100));
        }
        Ok(Self(file))
    }
}

/// The file name of a backup made at `now`. UTC, so names sort in the order they were made.
pub fn name_at(now: i64) -> String {
    let time = utc(now).replace(['-', ':'], "");
    let time = time.split('.').next().unwrap_or_default().replace('T', "-");
    format!("apivo-{time}.{EXTENSION}")
}

/// Writes a backup of `data` to `target`. Blocking.
pub fn make(data: &Path, target: &Path, now: i64) -> Result<Made, Trouble> {
    let _turn = Turn::take(data, PATIENCE)?;
    let folder = match target.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    if !folder.exists() {
        open::private_dir(folder).map_err(|error| cannot_write(folder, &error))?;
    }
    clear_leftovers(folder);
    room(data, folder)?;
    let work = tempfile::Builder::new()
        .prefix(".apivo-backup-")
        .tempdir_in(folder)
        .map_err(|error| cannot_write(folder, &error))?;
    let server = work.path().join(SERVER_DB);
    let runs = work.path().join(RUNS_DB);
    snapshot(&data.join(SERVER_DB), &server)?;
    snapshot(&data.join(RUNS_DB), &runs)?;

    let part = Part(folder.join(format!(".apivo-{}.part", random::hex_id::<8>()?)));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options
        .open(&part.0)
        .map_err(|error| cannot_write(folder, &error))?;
    let mut packing = Packing::new(file);
    let mut manifest = describe(&server, &runs, now)?;
    packing.add(SERVER_DB, &server)?;
    packing.add(RUNS_DB, &runs)?;
    add_blobs(&mut packing, data, &server)?;
    for name in [crate::config::FILE, sealed::FILE, "tls/cert.pem"] {
        let path = data.join(name);
        if path.try_exists()? {
            packing.add(name, &path)?;
        }
    }
    manifest.files = vec![];
    let (file, files) = packing.finish(manifest)?;
    file.sync_all()?;
    let bytes = file.metadata()?.len();
    drop(file);
    fs::rename(&part.0, target).map_err(|error| cannot_write(folder, &error))?;
    sync_folder(folder)?;
    Ok(Made {
        path: target.to_owned(),
        bytes,
        files,
        sealed: data.join(sealed::FILE).exists(),
    })
}

/// What a run that was killed left behind. Only one backup runs at a time, so nothing here is in use.
fn clear_leftovers(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(".apivo-backup-") {
            let _ = fs::remove_dir_all(entry.path());
        } else if name.starts_with(".apivo-") && name.ends_with(".part") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Removes the unfinished file however the backup fails.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        // Once renamed into place there is nothing left to remove.
        let _ = fs::remove_file(&self.0);
    }
}

fn cannot_write(folder: &Path, error: &std::io::Error) -> Trouble {
    Trouble::invalid(format!(
        "could not write the backup in {}: {error}",
        folder.display()
    ))
}

#[cfg(unix)]
pub fn sync_folder(folder: &Path) -> std::io::Result<()> {
    File::open(folder)?.sync_all()
}

/// Windows cannot open a folder this way, and writes the rename itself.
#[cfg(not(unix))]
pub fn sync_folder(_: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Twice the data: once for the copies of the databases, once for the backup itself.
fn room(data: &Path, folder: &Path) -> Result<(), Trouble> {
    let needed = 2 * ["server.db", "server.db-wal", "runs.db", "blobs"]
        .iter()
        .map(|name| disk::size_of(&data.join(name)))
        .sum::<u64>();
    match disk::space(folder) {
        Some(space) if space.free < needed => Err(Trouble::conflict(&format!(
            "not enough room in {} for a backup: {} MB free, up to {} MB needed",
            folder.display(),
            space.free >> 20,
            (needed >> 20) + 1,
        ))),
        _ => Ok(()),
    }
}

/// A consistent copy of a live database. Copying the file itself would miss what is still in its
/// `-wal`.
fn snapshot(from: &Path, to: &Path) -> Result<(), Trouble> {
    let db = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_secs(10))?;
    let to = to
        .to_str()
        .ok_or_else(|| Trouble::invalid("the backup folder has a name that cannot be used"))?;
    db.execute("VACUUM INTO ?1", [to])?;
    Ok(())
}

fn describe(server: &Path, runs: &Path, now: i64) -> Result<Manifest, Trouble> {
    let db = Connection::open(server)?;
    let version = |db: &Connection| db.pragma_query_value(None, "user_version", |r| r.get(0));
    let (id, seq) = db.query_row("SELECT server, seq FROM meta", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?;
    Ok(Manifest {
        format: archive::FORMAT,
        server: id,
        version: env!("CARGO_PKG_VERSION").into(),
        schema: version(&db)?,
        runs_schema: version(&Connection::open(runs)?)?,
        seq,
        at: now,
        files: vec![],
    })
}

/// Copies every file the snapshot refers to. Taken from the copy, not from the live database: a
/// file is never changed, and none is removed while the lock is held.
fn add_blobs(packing: &mut Packing, data: &Path, server: &Path) -> Result<(), Trouble> {
    let db = Connection::open(server)?;
    let mut query = db.prepare("SELECT hash FROM blob WHERE data IS NULL ORDER BY hash")?;
    let hashes = query.query_map([], |r| r.get::<_, String>(0))?;
    for hash in hashes {
        let hash = hash?;
        let name = archive::blob_name(&hash);
        let path = data.join(&name);
        if !path.try_exists()? {
            return Err(lost(&db, &hash, "is missing"));
        }
        if packing.add(&name, &path)? != hash {
            return Err(lost(&db, &hash, "is damaged"));
        }
    }
    Ok(())
}

fn lost(db: &Connection, hash: &str, what: &str) -> Trouble {
    let users = used_by(db, hash).unwrap_or_default();
    let users = match users.is_empty() {
        true => "nothing named".to_owned(),
        false => users.join(", "),
    };
    Trouble::conflict(&format!(
        "no backup was made: the stored file {hash} {what}. Used by: {users}"
    ))
}

/// Names of what refers to a stored file, so the owner knows what is affected.
fn used_by(db: &Connection, hash: &str) -> Result<Vec<String>, Trouble> {
    let mut query = db.prepare(
        "SELECT w.name || ' / ' || u.id FROM (
             SELECT workspace, id FROM item WHERE blob = ?1
             UNION SELECT workspace, item FROM item_version WHERE blob = ?1
             UNION SELECT workspace, root FROM blob_use WHERE hash = ?1
         ) u JOIN workspace w ON w.id = u.workspace LIMIT 5",
    )?;
    let rows = query.query_map([hash], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
