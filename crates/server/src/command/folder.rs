//! Thư mục dữ liệu đã có chủ chưa, có nhận làm của mình được không.

use std::{fs, io::ErrorKind, path::Path};

use crate::{config, data::open, door::error::Trouble};

/// Đã có chủ chưa. Không xem được thì là lỗi, kẻo người chạy nhầm tài khoản máy bị bảo đi chuẩn bị lại.
pub fn is_set_up(data: &Path) -> Result<bool, Trouble> {
    let path = data.join(open::SERVER_DB);
    let wrong =
        |error: String| Trouble::conflict(&format!("không mở được {}: {error}", path.display()));
    if !path
        .try_exists()
        .map_err(|error| wrong(error.to_string()))?
    {
        return Ok(false);
    }
    let has_owner = || -> Result<bool, Trouble> {
        let db = open::connect(&path, false)?;
        // Đứt ngay lúc dựng kho thì chưa có bảng nào.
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

/// Thư mục dữ liệu bị đóng lại cho riêng chủ máy, nên không nhận thư mục đang chứa thứ khác.
pub fn check(data: &Path) -> Result<(), Trouble> {
    let wrong = |error| Trouble::invalid(format!("không dùng được {}: {error}", data.display()));
    let entries = match fs::read_dir(data) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(wrong(error)),
    };
    for entry in entries {
        let name = entry.map_err(wrong)?.file_name();
        let name = name.to_string_lossy();
        // `server.db-wal` cũng là của mình.
        let known = name.starts_with('.')
            || OURS.contains(&name.as_ref())
            || name
                .strip_suffix("-wal")
                .or(name.strip_suffix("-shm"))
                .is_some_and(|db| OURS.contains(&db));
        if !known {
            return Err(Trouble::invalid(format!(
                "{} đang có {name}. Chọn một thư mục trống hoặc chưa có, server giữ nó cho riêng mình",
                data.display()
            )));
        }
    }
    Ok(())
}
