//! File locks per monitor: two processes never run one monitor, and the system releases the lock
//! when a process dies.

use std::{
    fs::{self, File, TryLockError},
    path::Path,
};

use s1post_store::id_from;

use crate::{ApiError, App};

/// Held until dropped.
pub(crate) struct Held {
    _file: File,
}

/// `None` when held elsewhere.
pub(crate) fn try_take(path: &Path) -> Result<Option<Held>, ApiError> {
    let open = || {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
    };
    let failed = |error: std::io::Error| {
        ApiError::refused(format!("could not lock {}: {error}", path.display()))
    };
    let file = open().map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Held { _file: file })),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(failed(error)),
    }
}

pub(crate) fn of_monitor(
    app: &App,
    workspace: &str,
    monitor: &str,
) -> Result<Option<Held>, ApiError> {
    // Users can type monitor IDs, so do not use them as file names directly.
    let name = id_from(&format!("{workspace}\n{monitor}"));
    try_take(&app.data_dir().join("monitor-running").join(name + ".lock"))
}
