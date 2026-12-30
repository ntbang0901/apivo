//! The folder holding this machine's data, and bringing over the one of the earlier name.
//!
//! The old folder is copied, never moved, so the earlier version still finds its data. The database
//! is put in place last: until it is there the move counts as not done and runs again.

use std::{
    fs::{self, File, TryLockError},
    io::{self, Read},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use rusqlite::{Connection, OpenFlags};

use crate::{BUSY, DATABASE};

/// Equals the `identifier` in `tauri.conf.json`, which names the app data folder.
pub const FOLDER: &str = "dev.apivo.desktop";
const EARLIER_FOLDER: &str = "dev.s1post.desktop";
const EARLIER_DATABASE: &str = "s1post.db";
/// The earlier version holds a lock on this file from the moment it opens until it quits.
const EARLIER_LOCK: &str = "monitor.lock";

/// What the earlier version kept beside its database. Locks, caches of datasets, links to its own
/// program and what a webview stores are not the user's data.
const CARRIED: [&str; 7] = [
    "key",
    "logs",
    "templates",
    "trash",
    "scratch",
    "sync-removed",
    "running",
];
/// Where the window was. Brought over before the window opens.
pub const WINDOW_STATE: &str = ".window-state.json";

/// Columns that hold a path, which may lead into the data folder.
const PATHS: [(&str, &str); 14] = [
    ("workspace", "path"),
    ("env_file", "path"),
    ("state", "value"),
    ("draft", "draft"),
    ("trash", "origin"),
    ("history", "request"),
    ("history", "report"),
    ("run", "targets"),
    ("run", "config"),
    ("run", "items"),
    ("run", "summary"),
    ("monitor", "removed"),
    ("monitor", "removed_path"),
    ("mock_run", "source"),
];

#[derive(Debug, thiserror::Error)]
pub enum HomeError {
    #[error("cannot find the app data folder on this machine")]
    NoHome,
    #[error(
        "could not bring your data from {from} to {to}: {why}. Nothing was removed; fix that, then open the app again"
    )]
    Move {
        from: String,
        to: String,
        why: String,
    },
    #[error(
        "the earlier version of this app is still running. Quit it so that its latest changes come along, then try again"
    )]
    InUse,
}

/// The place the system keeps the data of apps, as the window finds it.
pub fn base_dir() -> Option<PathBuf> {
    let given = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = std::env::home_dir;
    if cfg!(target_os = "macos") {
        Some(home()?.join("Library/Application Support"))
    } else if cfg!(windows) {
        given("APPDATA")
    } else {
        let own = given("XDG_DATA_HOME").filter(|dir| dir.is_absolute());
        own.or_else(|| Some(home()?.join(".local/share")))
    }
}

/// The place the system keeps the settings of apps, where the window keeps its position.
pub fn config_base_dir() -> Option<PathBuf> {
    if cfg!(any(target_os = "macos", windows)) {
        return base_dir();
    }
    let own = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let own = own.filter(|dir| dir.is_absolute());
    own.or_else(|| Some(std::env::home_dir()?.join(".config")))
}

/// The window reads its position before anything opens the data, so this comes first. Losing it
/// only costs a window of the usual size, so failures are ignored.
pub fn bring_window_state(config_base: &Path) {
    let from = config_base.join(EARLIER_FOLDER).join(WINDOW_STATE);
    let to = config_base.join(FOLDER).join(WINDOW_STATE);
    if to.exists() || !from.is_file() {
        return;
    }
    let _ = fs::create_dir_all(config_base.join(FOLDER)).and_then(|()| fs::copy(from, to));
}

/// A development build must not touch real data, so it has a folder of its own inside.
fn inside(folder: PathBuf, dev: bool) -> PathBuf {
    if dev { folder.join("dev") } else { folder }
}

/// The folder the app keeps its data in when nobody names another.
pub fn usual(base: &Path, dev: bool) -> PathBuf {
    inside(base.join(FOLDER), dev)
}

/// Where the earlier version kept it.
pub fn earlier(base: &Path, dev: bool) -> PathBuf {
    inside(base.join(EARLIER_FOLDER), dev)
}

/// The folder the earlier version used for what `data` holds now. `None` when `data` is not one of
/// the usual folders, so the earlier version used it as it is.
pub fn earlier_of(data: &Path) -> Option<PathBuf> {
    let dev = data.file_name()? == "dev";
    let folder = if dev { data.parent()? } else { data };
    let base = folder.parent()?;
    (folder.file_name()? == FOLDER).then(|| earlier(base, dev))
}

/// The data folder to open. `asked` is the folder named in the environment, `base` what
/// [`base_dir`] returns, `dev` whether this is a development build. In the usual folder, data of the
/// earlier name is brought over first, for which an earlier version still running gets `patience` to
/// quit: what it writes after the copy would be missing here.
pub fn data_dir(
    base: Option<&Path>,
    asked: Option<&Path>,
    dev: bool,
    patience: Duration,
) -> Result<PathBuf, HomeError> {
    if let Some(asked) = asked {
        // What the earlier version wrote into schedulers names its usual folder.
        let was_usual = base.is_some_and(|base| asked == earlier(base, dev));
        if !was_usual {
            return Ok(asked.to_owned());
        }
    }
    let base = base.ok_or(HomeError::NoHome)?;
    let (from, to) = (earlier(base, dev), usual(base, dev));
    if to.join(DATABASE).exists() || !from.join(EARLIER_DATABASE).exists() {
        return Ok(to);
    }
    let failed = |why| HomeError::Move {
        from: from.display().to_string(),
        to: to.display().to_string(),
        why,
    };
    // Whoever copies holds this lock too, so wait for one who does before judging it.
    let turn = take_turn(&to).map_err(failed)?;
    if to.join(DATABASE).exists() {
        return Ok(to);
    }
    let _alone = without_earlier(&from, patience)?;
    bring(&from, &to).map_err(failed)?;
    drop(turn);
    Ok(to)
}

/// The window, a command and a scheduled run may all be first; only one copies.
fn take_turn(to: &Path) -> Result<File, String> {
    let take = || {
        make_private(to)?;
        let turn = File::options()
            .create(true)
            .append(true)
            .open(to.join("move.lock"))?;
        turn.lock()?;
        Ok(turn)
    };
    take().map_err(|error: io::Error| error.to_string())
}

/// Keeps the earlier version from writing while its data is copied. `None` when it never ran, or
/// when the disk cannot tell.
fn without_earlier(from: &Path, patience: Duration) -> Result<Option<File>, HomeError> {
    let Ok(lock) = File::options().write(true).open(from.join(EARLIER_LOCK)) else {
        return Ok(None);
    };
    let until = Instant::now() + patience;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(Some(lock)),
            Err(TryLockError::Error(_)) => return Ok(None),
            Err(TryLockError::WouldBlock) if Instant::now() >= until => {
                return Err(HomeError::InUse);
            }
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// The database of a data folder. A folder the user named keeps the file it already has.
pub fn database_in(dir: &Path) -> PathBuf {
    let current = dir.join(DATABASE);
    let old = dir.join(EARLIER_DATABASE);
    if !current.exists() && old.exists() {
        old
    } else {
        current
    }
}

fn bring(from: &Path, to: &Path) -> Result<(), String> {
    let text = |error: io::Error| error.to_string();
    for name in CARRIED.into_iter().chain([WINDOW_STATE]) {
        copy(&from.join(name), &to.join(name))
            .map_err(|error| format!("cannot copy {name}: {error}"))?;
    }
    let part = to.join(format!("{DATABASE}.part"));
    copy_database(&from.join(EARLIER_DATABASE), &part)?;
    repath(&part, from, to).map_err(|error| error.to_string())?;
    // The database in place means done, so after a power cut it must not be there without the key.
    for needed in [&to.join("key"), &part] {
        match File::options().append(true).open(needed) {
            Ok(file) => file.sync_all().map_err(text)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(text(error)),
        }
    }
    fs::rename(&part, to.join(DATABASE)).map_err(text)
}

/// Creates the data folder, which holds cookies and history, closed to other accounts of the machine.
pub fn make_private(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Copies a file or folder and reads each copy back. Nothing to copy is fine.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let kind = match fs::symlink_metadata(from) {
        Ok(found) => found.file_type(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if kind.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let name = entry?.file_name();
            copy(&from.join(&name), &to.join(&name))?;
        }
        return Ok(());
    }
    // Left by an earlier try, and possibly read only, as the files of a Git repository are.
    match fs::remove_file(to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    if kind.is_symlink() {
        return link(&fs::read_link(from)?, to);
    }
    fs::copy(from, to)?;
    if !same(from, to)? {
        return Err(io::Error::other("the copy differs from the original"));
    }
    Ok(())
}

#[cfg(unix)]
fn link(target: &Path, at: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, at)
}

/// Making a link needs a right most Windows users lack, and the app follows none of them.
#[cfg(not(unix))]
fn link(_: &Path, _: &Path) -> io::Result<()> {
    Ok(())
}

fn same(one: &Path, other: &Path) -> io::Result<bool> {
    let (mut one, mut other) = (File::open(one)?, File::open(other)?);
    if one.metadata()?.len() != other.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let read = one.read(&mut left)?;
        if read == 0 {
            return Ok(true);
        }
        other.read_exact(&mut right[..read])?;
        if left[..read] != right[..read] {
            return Ok(false);
        }
    }
}

/// A snapshot that includes what is still in the write-ahead log, checked against the original.
fn copy_database(from: &Path, to: &Path) -> Result<(), String> {
    let text = |error: rusqlite::Error| error.to_string();
    match fs::remove_file(to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.to_string()),
        _ => {}
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let holder = Connection::open_with_flags(from, flags).map_err(text)?;
    holder.busy_timeout(BUSY).map_err(text)?;
    // Holds off writers, so the counts below are those of the snapshot.
    holder.execute_batch("BEGIN IMMEDIATE").map_err(text)?;
    let reader = Connection::open_with_flags(from, flags).map_err(text)?;
    reader.busy_timeout(BUSY).map_err(text)?;
    let place = to.to_str().ok_or("the folder name is not valid text")?;
    reader.execute("VACUUM INTO ?1", [place]).map_err(text)?;
    let copied = Connection::open_with_flags(to, flags).map_err(text)?;
    let sound: String = copied
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(text)?;
    if sound != "ok" || counts(&holder).map_err(text)? != counts(&copied).map_err(text)? {
        return Err("the copy of the database does not match the original".into());
    }
    Ok(())
}

fn counts(db: &Connection) -> rusqlite::Result<Vec<(String, i64)>> {
    let mut tables = db.prepare(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let names = tables.query_map([], |row| row.get::<_, String>(0))?;
    names
        .map(|name| {
            let name = name?;
            let count = db.query_row(&format!("SELECT count(*) FROM \"{name}\""), [], |row| {
                row.get(0)
            })?;
            Ok((name, count))
        })
        .collect()
}

/// Rewrites paths into the old folder, plain or inside JSON, to lead into the new one.
fn repath(database: &Path, from: &Path, to: &Path) -> rusqlite::Result<()> {
    let db = Connection::open(database)?;
    let text = |path: &Path| path.display().to_string();
    // A workspace path may have been stored with the links on the way resolved.
    let resolved = from.canonicalize().unwrap_or_else(|_| from.to_owned());
    let olds = [text(from), text(&resolved)];
    let new = text(to);
    let quoted = |path: &str| serde_json::Value::from(path).to_string();
    let inner = |path: &str| quoted(path).trim_matches('"').to_owned();
    let mut pairs = vec![];
    for old in &olds {
        for separator in ["/", std::path::MAIN_SEPARATOR_STR] {
            let (old_dir, new_dir) = (format!("{old}{separator}"), format!("{new}{separator}"));
            pairs.push((inner(&old_dir), inner(&new_dir)));
            pairs.push((old_dir, new_dir));
        }
        pairs.push((quoted(old), quoted(&new)));
    }
    for (table, column) in PATHS {
        // A database of an older version lacks the newer tables.
        let there = db
            .prepare("SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2")?
            .exists([table, column])?;
        if !there {
            continue;
        }
        for old in &olds {
            db.execute(
                &format!("UPDATE \"{table}\" SET \"{column}\" = ?2 WHERE \"{column}\" = ?1"),
                [old, &new],
            )?;
        }
        for (old, new) in &pairs {
            db.execute(
                &format!(
                    "UPDATE \"{table}\" SET \"{column}\" = replace(\"{column}\", ?1, ?2) \
                     WHERE instr(\"{column}\", ?1) > 0"
                ),
                [old, new],
            )?;
        }
    }
    Ok(())
}
