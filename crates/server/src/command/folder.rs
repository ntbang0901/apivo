//! Whether the data folder already has an owner, and whether it can be taken over.

use std::{fs, io::ErrorKind, path::Path};

use crate::{config, data::open, door::error::Trouble};

/// Whether it already has an owner. Failing to look is an error, or someone running under the wrong
/// user account would be told to set up again.
pub fn is_set_up(data: &Path) -> Result<bool, Trouble> {
    let path = data.join(open::SERVER_DB);
    let wrong =
        |error: String| Trouble::conflict(&format!("could not open {}: {error}", path.display()));
    if !path
        .try_exists()
        .map_err(|error| wrong(error.to_string()))?
    {
        return Ok(false);
    }
    let has_owner = || -> Result<bool, Trouble> {
        let db = open::connect(&path, false)?;
        // Stopped while the store was being built, so there is no table yet.
        if !db.table_exists(None, "account")? {
            return Ok(false);
        }
        Ok(db.query_row("SELECT EXISTS (SELECT 1 FROM account)", [], |r| r.get(0))?)
    };
    has_owner().map_err(|error| wrong(error.to_string()))
}

const OURS: [&str; 8] = [
    config::FILE,
    "key",
    "tls",
    "lock",
    "blobs",
    open::SERVER_DB,
    open::RUNS_DB,
    "lost+found",
];

/// The data folder is locked down to its owner, so a folder holding other things is not accepted.
pub fn check(data: &Path) -> Result<(), Trouble> {
    let wrong = |error| Trouble::invalid(format!("cannot use {}: {error}", data.display()));
    let entries = match fs::read_dir(data) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(wrong(error)),
    };
    for entry in entries {
        let name = entry.map_err(wrong)?.file_name();
        let name = name.to_string_lossy();
        // `server.db-wal` is ours too.
        let known = name.starts_with('.')
            || OURS.contains(&name.as_ref())
            || name
                .strip_suffix("-wal")
                .or(name.strip_suffix("-shm"))
                .is_some_and(|db| OURS.contains(&db));
        if !known {
            return Err(Trouble::invalid(format!(
                "{} already contains {name}. Choose an empty folder or a new one; the server \
                    keeps it to itself",
                data.display()
            )));
        }
    }
    Ok(())
}
