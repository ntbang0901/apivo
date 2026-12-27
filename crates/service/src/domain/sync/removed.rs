//! Bản cuối của những file định nghĩa mà đồng bộ đã cất đi, để còn lấy lại được. Monitor thì nằm ở
//! chỗ monitor đã xóa, còn phần tử trong cây nằm ở thùng rác.

use std::{fs, path::PathBuf};

use s1post_sync::file_id;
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
    app.data_dir()
        .join("sync-removed")
        .join(workspace)
        .join(item)
}

/// ID của những monitor và file định nghĩa đã bị đồng bộ hay người dùng cất đi mà còn lấy lại được.
async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<String>, ApiError> {
    let workspace = ctx.space()?.id.clone();
    let rows = ctx.db().monitor_rows(&workspace)?;
    let kept = fs::read_dir(place(&ctx.app, &workspace, ""));
    let kept: Vec<String> = (kept.into_iter().flatten())
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    let here = ctx
        .files(|files| {
            let definitions = files.definitions()?;
            let mut here: Vec<String> = definitions.iter().map(|path| file_id(path)).collect();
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
    /// Đường dẫn tính từ gốc workspace.
    path: String,
}

async fn restore(ctx: Ctx, params: RestoreFile) -> Result<(), ApiError> {
    let workspace = ctx.space()?.id.clone();
    let path = params.path;
    // ID suy từ đường dẫn nên tên gửi lên không chỉ được sang file nào khác trong thư mục giữ.
    let kept = place(&ctx.app, &workspace, &file_id(&path));
    let bytes = fs::read(&kept)
        .map_err(|_| ApiError::refused("there is no kept copy of this file to bring back"))?;
    let is_taken = ctx
        .files(move |files| {
            if let Ok(there) = fs::read(files.definition_file(&path)?) {
                return Ok(there != bytes);
            }
            files.write_definition(&path, &bytes).map(|_| false)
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
