//! Xóa hẳn những monitor nằm trong thùng rác quá hạn.

use s1post_local::{MonitorRow, now};
use s1post_store::read_monitors;

use crate::{ApiError, App};

pub(crate) fn purge(app: &App, before: i64) -> Result<(), ApiError> {
    let db = app.db();
    for row in db.binned_monitors(before)? {
        match has_file(app, &row)? {
            // Git đã đưa file về, nên kết quả của nó phải còn. Người dùng đã xóa nó ở máy này thì nó
            // không tự gửi request lại.
            true => db.enable_monitor(&row.workspace, &row.monitor, false, "", now())?,
            false => db.purge_monitor(&row.workspace, &row.monitor)?,
        }
    }
    Ok(())
}

fn has_file(app: &App, row: &MonitorRow) -> Result<bool, ApiError> {
    let Some(workspace) = app.db().workspace(&row.workspace)? else {
        return Ok(false);
    };
    let found = read_monitors(workspace.path.as_ref()).unwrap_or_default();
    Ok(found.iter().any(|entry| entry.id == row.monitor))
}
