//! Vào một workspace: thư mục này ứng với dữ liệu nào trên máy.

use std::{
    fs,
    path::{Path, PathBuf},
};

use s1post_store::{Workspace, id_from};

use super::WorkspaceInfo;
use crate::{ApiError, AppEvent, ctx::Ctx, space::Space};

/// Đường dẫn thật, để hai cách viết cùng một thư mục không bị coi là hai nơi.
pub(super) fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

pub(super) fn enter(ctx: &Ctx, files: Workspace) -> Result<WorkspaceInfo, ApiError> {
    let id = local_id(ctx, &files)?;
    let info = WorkspaceInfo::of(&id, &files);
    let manifest = files.manifest().id.clone();
    let space = settle(ctx, id, files)?;
    space.join();
    ctx.db()
        .remember_workspace(&info.id, &manifest, &info.path, &info.name)?;
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    info.with_own_look(ctx)
}

/// Chỗ dùng chung của mọi cửa sổ mở thư mục này. Thư mục vừa sang chỗ khác thì các cửa sổ đang mở
/// chỗ cũ được báo để mở lại.
pub(super) fn settle(
    ctx: &Ctx,
    id: String,
    files: Workspace,
) -> Result<std::sync::Arc<Space>, ApiError> {
    let old = ctx.app.space(&id);
    if let Some(space) = &old
        && real(&space.root) == real(files.root())
    {
        return Ok(space.clone());
    }
    let path = files.root().display().to_string();
    let space = Space::open(&ctx.app, id.clone(), files)?;
    if let Some(old) = &old {
        space.take_over(old);
    }
    ctx.app.add_space(space.clone());
    if old.is_some() {
        ctx.app.emit(Some(id), AppEvent::WorkspaceMoved { path });
    }
    Ok(space)
}

/// Thường là ID trong file. Bản chép tay hay một worktree khác của cùng repo mang cùng ID đó, nhưng
/// phải có nháp, lịch sử và giá trị bí mật riêng.
fn local_id(ctx: &Ctx, files: &Workspace) -> Result<String, ApiError> {
    let manifest = &files.manifest().id;
    let root = real(files.root());
    let from_path = || id_from(&format!("{manifest}{}", root.display()));
    let rows = ctx.db().workspaces()?;
    let is_same = |row: &&s1post_local::WorkspaceRow| {
        (manifest.is_empty() || row.manifest == *manifest) && real(Path::new(&row.path)) == root
    };
    if let Some(row) = rows.iter().find(is_same) {
        return Ok(row.id.clone());
    }
    if manifest.is_empty() {
        return Ok(from_path());
    }
    let mut twins = rows.iter().filter(|row| row.manifest == *manifest);
    if let Some(moved) = twins.find(|row| !holds(Path::new(&row.path), manifest)) {
        return Ok(moved.id.clone());
    }
    let taken = rows.iter().any(|row| row.id == *manifest);
    Ok(if taken { from_path() } else { manifest.clone() })
}

/// Thư mục này còn đúng là workspace mang ID đó.
pub(super) fn holds(root: &Path, manifest: &str) -> bool {
    Workspace::is_workspace(root)
        && Workspace::read_manifest(root)
            .is_ok_and(|found| found.id.is_empty() || found.id == manifest)
}
