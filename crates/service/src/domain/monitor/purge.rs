//! Purges monitors that stayed in the trash past retention.

use s1post_local::{MonitorRow, now};
use s1post_store::read_monitors;

use crate::{ApiError, App};

pub(crate) fn purge(app: &App, before: i64) -> Result<(), ApiError> {
    let db = app.db();
    for row in db.binned_monitors(before)? {
        match has_file(app, &row)? {
            // Git brought the file back, so its results must stay. Deleted on this machine by the
            // user, it does not start sending again on its own.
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
