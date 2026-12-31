//! Last copies of shared files sync removed, so they can be recovered. Monitors sit with deleted
//! monitors and tree items in the trash.

use std::{fs, path::PathBuf};

use apivo_shared::workspace::folder_in;
use apivo_sync::file_id;
use serde::Deserialize;
use ts_rs::TS;

use crate::{
    ApiError, App,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("sync.removedBeside", list),
        Route::new("sync.restoreFile", restore),
    ]
}

pub(super) fn place(app: &App, workspace: &str, item: &str) -> PathBuf {
    folder_in(&app.data_dir().join("sync-removed"), workspace).join(item)
}

/// IDs of monitors and shared files removed by sync or the user and still recoverable.
async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<String>, ApiError> {
    let workspace = ctx.space()?.id.clone();
    let rows = ctx.db().monitor_rows(&workspace)?;
    let kept = fs::read_dir(place(&ctx.app, &workspace, ""));
    let kept: Vec<String> = (kept.into_iter().flatten())
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    let here = ctx
        .files(|files| {
            let shared = files.shared_files()?;
            let mut here: Vec<String> = shared.iter().map(|path| file_id(path)).collect();
            here.extend(files.monitors().iter().map(|one| one.id.clone()));
            Ok(here)
        })
        .await?;
    let monitors = (rows.into_iter())
        .filter(|row| row.removed.is_some())
        .map(|row| row.monitor);
    Ok(monitors
        .chain(kept)
        .filter(|id| !here.contains(id))
        .collect())
}

#[derive(Deserialize, TS)]
struct RestoreFile {
    /// Path from the workspace root.
    path: String,
}

async fn restore(ctx: Ctx, params: RestoreFile) -> Result<(), ApiError> {
    let workspace = ctx.space()?.id.clone();
    let path = params.path;
    // The ID derives from the path, so a sent name cannot point at another file in the keep
    // directory.
    let kept = place(&ctx.app, &workspace, &file_id(&path));
    let bytes = fs::read(&kept)
        .map_err(|_| ApiError::refused("there is no kept copy of this file to bring back"))?;
    let is_taken = ctx
        .files(move |files| {
            if let Ok(there) = fs::read(files.shared_file(&path)?) {
                return Ok(there != bytes);
            }
            files.write_shared(&path, &bytes).map(|_| false)
        })
        .await?;
    if is_taken {
        return Err(ApiError::refused(
            "another file is already there, so nothing was overwritten. Rename that file, then bring this one back",
        ));
    }
    ctx.app.sync().changed(&workspace);
    Ok(())
}
