//! Biến khu nháp thành một workspace thật.

use std::{io, path::PathBuf};

use s1post_store::Workspace;
use serde::Deserialize;
use ts_rs::TS;

use super::{WorkspaceInfo, absorb, change_manifest, entry, place, read, scratch};
use crate::{ApiError, ctx::Ctx};

#[derive(Deserialize, TS)]
pub(super) struct AdoptScratch {
    path: String,
    name: String,
}

/// Thư mục đích còn trống thì dời nguyên thư mục khu nháp sang đó, nên mọi thứ máy này giữ cho nó
/// đi theo. Đã có file, hoặc nằm ở ổ đĩa khác, thì tạo workspace mới ở đó rồi chuyển mọi thứ vào.
pub(super) async fn adopt(ctx: Ctx, params: AdoptScratch) -> Result<WorkspaceInfo, ApiError> {
    let _alone = ctx.app.scratch().lock().await;
    let name = params.name.trim().to_owned();
    if name.is_empty() {
        return Err(ApiError::invalid("the workspace needs a name"));
    }
    let row =
        scratch::current(&ctx)?.ok_or_else(|| ApiError::not_found("the scratch space is empty"))?;
    let to = place::expand(&params.path)?;
    place::refuse_home(&to)?;
    if Workspace::is_workspace(&to) {
        return Err(ApiError::refused(
            "this directory is already a workspace. Move the scratch space into that workspace",
        ));
    }
    scratch::refuse(&ctx, &to.display().to_string())?;
    absorb::refuse_running(&ctx, &row.id)?;
    if place::is_empty(&to) {
        let space = ctx.app.space(&row.id);
        let (from, target) = (PathBuf::from(&row.path), to.clone());
        let moved =
            tokio::task::spawn_blocking(move || place::move_folder(space.as_ref(), &from, &target))
                .await?;
        match moved {
            Ok(()) => {
                // Cửa sổ được báo mở lại chỗ mới ngay trong `settle_at`, lúc đó tên phải có trong file.
                write_name(to.clone(), name.clone()).await?;
                place::settle_at(&ctx, &row.id, to).await?;
                return change_manifest(&ctx, &row.id, |manifest| manifest.name = name).await;
            }
            Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {}
            Err(error) => return Err(place::not_moved(&error)),
        }
    }
    let files = tokio::task::spawn_blocking(move || Workspace::create(to, &name)).await??;
    let info = entry::enter(&ctx, files)?;
    absorb::everything(&ctx, &info.path)
        .await
        .map_err(|error| {
            ApiError::refused(format!(
                "created the workspace at {}, but could not bring the scratch space over: {}. The scratch space is unchanged",
                info.path, error.message
            ))
        })?;
    Ok(info)
}

async fn write_name(root: PathBuf, name: String) -> Result<(), ApiError> {
    let mut files = read(root).await?;
    tokio::task::spawn_blocking(move || {
        let mut manifest = files.manifest().clone();
        manifest.name = name;
        files.set_manifest(manifest)
    })
    .await??;
    Ok(())
}
