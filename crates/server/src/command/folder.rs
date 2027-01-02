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

const OURS: [&str; 16] = [
    config::FILE,
    "backup-left",
    "backups",
    "backup-record.json",
    "key.sealed",
    "status.json",
    "logs",
    "key",
    "key.lock",
    "tls",
    "lock",
    "backup.lock",
    "blobs",
    open::SERVER_DB,
    open::RUNS_DB,
    "lost+found",
];

/// The data folder is locked down to its owner, so a folder holding other things is not accepted.
pub fn check(data: &Path) -> Result<(), Trouble> {
    #[cfg(unix)]
    belongs_to(data, rustix::process::geteuid().as_raw())?;
    holds_only_ours(data, None)
}

/// `besides`: a file that may lie there, such as the backup being restored.
pub fn holds_only_ours(data: &Path, besides: Option<&Path>) -> Result<(), Trouble> {
    let besides = besides.and_then(|file| file.canonicalize().ok());
    let wrong = |error| Trouble::invalid(format!("cannot use {}: {error}", data.display()));
    let entries = match fs::read_dir(data) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(wrong(error)),
    };
    for entry in entries {
        let entry = entry.map_err(wrong)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // `server.db-wal` is ours too, and so is the draft left by a server killed while writing.
        let known = name.starts_with('.')
            || OURS.contains(&name.as_ref())
            || name
                .strip_suffix("-wal")
                .or(name.strip_suffix("-shm"))
                .or(name.strip_suffix(".new"))
                .is_some_and(|ours| OURS.contains(&ours))
            || (besides.is_some() && entry.path().canonicalize().ok() == besides);
        if !known {
            return Err(Trouble::invalid(format!(
                "{} already contains {name}. Choose an empty folder or a new one; the server needs \
                 it for itself",
                data.display()
            )));
        }
    }
    Ok(())
}

/// Root can write into the folder of the service, and whatever it makes there the service could
/// not read afterwards: a backup folder, a restored database.
pub fn not_as_root(data: &Path) -> Result<(), Trouble> {
    #[cfg(unix)]
    kept_from_root(data, rustix::process::geteuid().as_raw())?;
    let _ = data;
    Ok(())
}

#[cfg(unix)]
fn kept_from_root(data: &Path, me: u32) -> Result<(), Trouble> {
    use std::os::unix::fs::MetadataExt as _;
    match fs::metadata(data) {
        Ok(found) if me == 0 && found.uid() != 0 => Err(Trouble::invalid(format!(
            "{} belongs to another user, who could not read what root writes there. Run it as that \
             user, with sudo -u '#{}' before the command",
            data.display(),
            found.uid()
        ))),
        _ => Ok(()),
    }
}

/// What setup writes only its author can read, so a folder made for another user, the service's,
/// would be left unreadable to it.
#[cfg(unix)]
fn belongs_to(data: &Path, me: u32) -> Result<(), Trouble> {
    use std::os::unix::fs::MetadataExt as _;
    // A folder that is missing or cannot be looked at is told apart by the caller.
    let Ok(found) = fs::metadata(data) else {
        return Ok(());
    };
    if found.uid() == me {
        return Ok(());
    }
    Err(Trouble::invalid(format!(
        "{} belongs to another user, who could not read what setup writes there. Run it as that \
         user: sudo -u '#{}' {}",
        data.display(),
        found.uid(),
        super::typed_once(data, "setup")
    )))
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::MetadataExt as _;

    use super::*;

    /// `sudo apivo-server setup` on the folder made for the service user would write files that
    /// only root can read, and report success.
    #[test]
    fn root_does_not_write_into_the_folder_of_the_service() {
        let dir = tempfile::tempdir().unwrap();
        let owner = fs::metadata(dir.path()).unwrap().uid();
        kept_from_root(dir.path(), owner).unwrap();
        kept_from_root(&dir.path().join("not there yet"), 0).unwrap();
        if owner != 0 {
            let said = kept_from_root(dir.path(), 0).unwrap_err().to_string();
            assert!(said.contains(&format!("sudo -u '#{owner}'")), "{said}");
        }
    }

    #[test]
    fn a_folder_of_another_user_is_not_set_up() {
        let dir = tempfile::tempdir().unwrap();
        let owner = fs::metadata(dir.path()).unwrap().uid();
        belongs_to(dir.path(), owner).unwrap();
        belongs_to(&dir.path().join("not there yet"), owner + 1).unwrap();
        let said = belongs_to(dir.path(), owner + 1).unwrap_err().to_string();
        assert!(said.contains(&format!("sudo -u '#{owner}' ")), "{said}");
        assert!(said.contains("setup"), "{said}");
    }
}
