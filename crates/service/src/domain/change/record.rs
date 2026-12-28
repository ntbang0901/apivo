//! Records every change to an item, whether the app wrote it or the file was edited outside.

use s1post_local::{ItemVersion, now};
pub(crate) use s1post_shared::changes::Shadow;

use crate::{ApiError, App};

/// Writes versions to the database. On failure the user's action still completes and only history
/// is lost.
pub(crate) fn save(app: &App, workspace: &str, versions: &[ItemVersion]) {
    if versions.is_empty() {
        return;
    }
    let keep = app.settings().changes.keep;
    if let Err(error) = app.db().record_changes(workspace, versions, now(), keep) {
        let why = crate::diary::scrub(&error.to_string());
        app.diary()
            .note(&format!("could not write the change history: {why}"));
    }
}

/// Drops versions older than the retention period.
pub(crate) fn prune(app: &App, workspace: &str) -> Result<(), ApiError> {
    let days = app.settings().changes.days;
    if days > 0 {
        let before = now() - i64::from(days) * 24 * 60 * 60 * 1000;
        app.db().prune_changes(workspace, before)?;
    }
    Ok(())
}
