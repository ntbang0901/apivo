use std::{
    fs::{self, File, OpenOptions, TryLockError},
    path::Path,
    time::Duration,
};

use rusqlite::{Connection, params};

use crate::{
    door::error::Trouble,
    ops::upgrade::{self, Upgrade},
    random,
};

pub const SERVER_DB: &str = "server.db";
pub const RUNS_DB: &str = "runs.db";
pub const SERVER_STEPS: &[&str] = &[include_str!("schema/1.sql")];
pub const RUNS_STEPS: &[&str] = &[include_str!("runs/1.sql")];

/// Creates a folder only the machine's owner can enter.
pub fn private_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes a file only the owner can read, replacing any old one.
pub fn private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Keeps two servers from opening the same folder. Released when the file is closed.
pub fn lock(dir: &Path) -> Result<File, Trouble> {
    let file = File::create(dir.join("lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(Trouble::conflict(
            "another server already has this data folder open",
        )),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// `durable`: once answered, it is on disk, even through a power cut.
pub fn connect(path: &Path, durable: bool) -> Result<Connection, Trouble> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "journal_mode", "wal")?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.pragma_update(None, "secure_delete", true)?;
    db.pragma_update(None, "synchronous", if durable { "full" } else { "normal" })?;
    if durable && cfg!(target_os = "macos") {
        db.pragma_update(None, "fullfsync", true)?;
    }
    Ok(db)
}

pub fn migrate(db: &mut Connection, steps: &[&str]) -> Result<(), Trouble> {
    let version: u32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let missing = steps.get(version as usize..).ok_or_else(|| {
        Trouble::conflict(
            "the data was created by a newer apivo-server; update, then open it again",
        )
    })?;
    if missing.is_empty() {
        return Ok(());
    }
    let change = db.transaction()?;
    for step in missing {
        change.execute_batch(step)?;
    }
    change.pragma_update(None, "user_version", steps.len() as u32)?;
    change.commit()?;
    Ok(())
}

/// Opens both data files, upgrades them and returns the connection to `server.db`.
pub fn prepare(dir: &Path) -> Result<Connection, Trouble> {
    let safety = dir.join("backups");
    let (server, runs) = (dir.join(SERVER_DB), dir.join(RUNS_DB));
    let of = |file, steps, durable| Upgrade {
        file,
        steps,
        durable,
    };
    let both = [
        of(&server, SERVER_STEPS, true),
        of(&runs, RUNS_STEPS, false),
    ];
    upgrade::databases(&both, &safety)?;
    let db = connect(&server, true)?;
    db.execute(
        "INSERT OR IGNORE INTO meta (one, server, seq, floor) VALUES (1, ?1, 0, 0)",
        params![random::hex_id::<16>()?],
    )?;
    upgrade::stamp(&db, apivo_local::now())?;
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_from_a_newer_server_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let db = prepare(dir.path()).unwrap();
        db.pragma_update(None, "user_version", 99).unwrap();
        drop(db);
        let error = prepare(dir.path()).unwrap_err();
        assert!(error.to_string().contains("newer"), "{error}");
    }

    #[test]
    fn a_second_server_may_not_open_the_same_folder() {
        let dir = tempfile::tempdir().unwrap();
        let held = lock(dir.path()).unwrap();
        assert!(lock(dir.path()).is_err());
        drop(held);
        lock(dir.path()).unwrap();
    }
}
