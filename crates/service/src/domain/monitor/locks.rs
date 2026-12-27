//! Khóa file theo monitor: hai tiến trình không cùng chạy một monitor, và tiến trình chết thì hệ điều
//! hành tự nhả khóa.

use std::{
    fs::{self, File, TryLockError},
    path::Path,
};

use s1post_store::id_from;

use crate::{ApiError, App};

/// Giữ tới khi bị bỏ.
pub(crate) struct Held {
    _file: File,
}

/// `None` khi nơi khác đang giữ.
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
        ApiError::refused(format!("không khóa được {}: {error}", path.display()))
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
    // ID monitor do người dùng gõ tay được, nên không dùng thẳng làm tên file.
    let name = id_from(&format!("{workspace}\n{monitor}"));
    try_take(&app.data_dir().join("monitor-running").join(name + ".lock"))
}
