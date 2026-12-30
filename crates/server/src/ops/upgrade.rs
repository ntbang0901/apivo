//! Raises data written by an earlier version: a copy is kept, the steps are tried on another copy,
//! and only then run on the data itself.

use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::Connection;

use crate::{
    data::open::{self, private_dir},
    door::error::Trouble,
};

const VERSION: &str = "server.version";

/// One database and all its steps.
pub struct Upgrade<'a> {
    pub file: &'a Path,
    pub steps: &'a [&'a str],
    pub durable: bool,
}

/// Brings every database up to its steps. The copies taken before are kept in `safety`. The steps of
/// all are tried first, so one that fails leaves all of them at the version the earlier server reads.
pub fn databases(all: &[Upgrade], safety: &Path) -> Result<(), Trouble> {
    let mut ready = vec![];
    for one in all {
        let db = open::connect(one.file, one.durable)?;
        let version: u32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version as usize > one.steps.len() {
            return Err(newer(&db));
        }
        let is_old = version > 0 && (version as usize) < one.steps.len();
        if is_old {
            try_out(&db, one, safety)?;
        }
        ready.push((db, one.steps, is_old));
    }
    for (mut db, steps, is_old) in ready {
        open::migrate(&mut db, steps)?;
        if is_old {
            verify(&db)?;
        }
    }
    Ok(())
}

fn try_out(db: &Connection, one: &Upgrade, safety: &Path) -> Result<(), Trouble> {
    let kept = copy_before(db, one.file, safety)?;
    rehearse(&kept, one.steps, safety).map_err(|error| {
        Trouble::conflict(&format!(
            "the data could not be upgraded and was not changed: {error}. A copy from before is at \
             {}; keep using the earlier apivo-server until this is fixed",
            kept.display()
        ))
    })
}

/// Remembers who opened the data last, so an older server can say which version it needs.
pub fn stamp(db: &Connection, now: i64) -> Result<(), Trouble> {
    db.execute(
        "INSERT INTO setting (key, value, at) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = ?2, at = ?3 WHERE value <> ?2",
        (VERSION, env!("CARGO_PKG_VERSION"), now),
    )?;
    Ok(())
}

fn newer(db: &Connection) -> Trouble {
    let last: Result<String, _> = db.query_row(
        "SELECT value FROM setting WHERE key = ?1",
        [VERSION],
        |row| row.get(0),
    );
    let needed = match last {
        Ok(version) => format!("apivo-server {version} or newer"),
        Err(_) => "a newer apivo-server".to_owned(),
    };
    Trouble::conflict(&format!(
        "the data was created by a newer apivo-server; this one is {}. Install {needed}, then open \
         it again",
        env!("CARGO_PKG_VERSION")
    ))
}

fn copy_before(db: &Connection, file: &Path, safety: &Path) -> Result<PathBuf, Trouble> {
    private_dir(safety)?;
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let kept = safety.join(format!("before-{}-{name}.db", env!("CARGO_PKG_VERSION")));
    // An earlier attempt left it; the data has not changed since, or it would not be tried again.
    if kept.exists() {
        fs::remove_file(&kept)?;
    }
    let to = kept
        .to_str()
        .ok_or_else(|| Trouble::invalid("the data folder has a name that cannot be used"))?;
    db.execute("VACUUM INTO ?1", [to])?;
    Ok(kept)
}

fn rehearse(kept: &Path, steps: &[&str], safety: &Path) -> Result<(), Trouble> {
    let work = tempfile::Builder::new()
        .prefix(".upgrade-")
        .tempdir_in(safety)?;
    let trial = work.path().join("trial.db");
    fs::copy(kept, &trial)?;
    let mut db = open::connect(&trial, false)?;
    open::migrate(&mut db, steps)?;
    verify(&db)
}

fn verify(db: &Connection) -> Result<(), Trouble> {
    let sound: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if sound != "ok" {
        return Err(Trouble::conflict(&format!(
            "the database is corrupted: {sound}"
        )));
    }
    if db.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(Trouble::conflict(
            "the database refers to rows it does not hold",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "CREATE TABLE setting(key TEXT PRIMARY KEY, value TEXT NOT NULL, by TEXT, at INTEGER NOT NULL);
        CREATE TABLE thing(name TEXT);
        INSERT INTO thing VALUES ('kept');";
    const TWO: &str = "ALTER TABLE thing ADD COLUMN size INTEGER;";

    fn database(file: &Path, steps: &[&str], safety: &Path) -> Result<Connection, Trouble> {
        let one = Upgrade {
            file,
            steps,
            durable: false,
        };
        databases(&[one], safety)?;
        open::connect(file, false)
    }

    fn first(dir: &Path) -> PathBuf {
        let file = dir.join("server.db");
        drop(database(&file, &[ONE], &dir.join("backups")).unwrap());
        file
    }

    #[test]
    fn a_step_that_fails_leaves_the_data_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let file = first(dir.path());
        let before = fs::read(&file).unwrap();
        let broken = "ALTER TABLE thing ADD COLUMN size INTEGER; INSERT INTO nowhere VALUES (1);";
        let safety = dir.path().join("backups");
        let error = database(&file, &[ONE, broken], &safety)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("not changed") && error.contains("before-"),
            "{error}"
        );
        assert_eq!(fs::read(&file).unwrap(), before);
        // Fixed in a later build: it goes through.
        let db = database(&file, &[ONE, TWO], &safety).unwrap();
        let names: i64 = db
            .query_row("SELECT count(size) + count(name) FROM thing", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(names, 1);
    }

    #[test]
    fn a_step_that_fails_in_the_second_database_leaves_the_first_alone() {
        let dir = tempfile::tempdir().unwrap();
        let server = first(dir.path());
        let runs = dir.path().join("runs.db");
        let safety = dir.path().join("backups");
        database(&runs, &[ONE], &safety).unwrap();
        let of = |file, steps| Upgrade {
            file,
            steps,
            durable: false,
        };
        let broken = [ONE, "INSERT INTO nowhere VALUES (1);"];
        let both = [of(&server, &[ONE, TWO][..]), of(&runs, &broken)];
        let error = databases(&both, &safety).unwrap_err().to_string();
        assert!(error.contains("not changed"), "{error}");
        // The earlier server still opens it.
        database(&server, &[ONE], &safety).unwrap();
        database(&runs, &[ONE], &safety).unwrap();
    }

    #[test]
    fn a_copy_from_before_the_upgrade_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = first(dir.path());
        let safety = dir.path().join("backups");
        database(&file, &[ONE, TWO], &safety).unwrap();
        let kept: Vec<_> = fs::read_dir(&safety).unwrap().flatten().collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        let db = Connection::open(kept[0].path()).unwrap();
        let version: u32 = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1);
    }

    #[test]
    fn an_upgrade_that_was_cut_off_can_be_run_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = first(dir.path());
        let safety = dir.path().join("backups");
        let mut db = open::connect(&file, false).unwrap();
        // Spills the unfinished work to disk at once.
        db.pragma_update(None, "cache_size", 0).unwrap();
        let change = db.transaction().unwrap();
        change.execute_batch(TWO).unwrap();
        change
            .execute_batch("INSERT INTO thing (name) SELECT hex(randomblob(5000)) FROM thing")
            .unwrap();
        // What a server killed here would leave on disk.
        let dead = tempfile::tempdir().unwrap();
        for name in ["server.db", "server.db-wal"] {
            fs::copy(dir.path().join(name), dead.path().join(name)).unwrap();
        }
        let file = dead.path().join("server.db");
        let db = database(&file, &[ONE, TWO], &safety).unwrap();
        let rows: i64 = db
            .query_row("SELECT count(*) FROM thing", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1);
    }

    #[test]
    fn an_older_server_says_which_version_it_needs() {
        let dir = tempfile::tempdir().unwrap();
        let file = first(dir.path());
        let db = database(&file, &[ONE], &dir.path().join("backups")).unwrap();
        stamp(&db, 1).unwrap();
        db.pragma_update(None, "user_version", 2).unwrap();
        drop(db);
        let error = database(&file, &[ONE], &dir.path().join("backups"))
            .unwrap_err()
            .to_string();
        let needed = format!("apivo-server {} or newer", env!("CARGO_PKG_VERSION"));
        assert!(error.contains(&needed), "{error}");
    }
}
