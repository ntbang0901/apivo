//! Vào một workspace: thư mục này ứng với dữ liệu nào trên máy.

use std::path::Path;

use s1post_shared::workspace::local_id;
pub(crate) use s1post_shared::workspace::real;
use s1post_store::{Manifest, StoreError, Workspace};

use super::{WorkspaceInfo, place, read};
use crate::{ApiError, AppEvent, ctx::Ctx, domain::trash, space::Space};

/// Đường dẫn thật, để hai cách viết cùng một thư mục không bị coi là hai nơi.
pub(super) fn enter(ctx: &Ctx, files: Workspace) -> Result<WorkspaceInfo, ApiError> {
    let id = local_id(ctx.db(), &files)?;
    let info = WorkspaceInfo::of(&id, &files);
    let manifest = files.manifest().id.clone();
    let space = settle(ctx, id, files)?;
    space.join();
    ctx.app.sync().opened(&ctx.app, &space);
    ctx.db()
        .remember_workspace(&info.id, &manifest, &info.path, &info.name)?;
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    trash::sweep(&ctx.app);
    info.on_this_machine(ctx)
}

/// Để làm một việc với workspace ở thư mục khác. Nó đang mở thì dùng chung, chưa mở thì chỉ mở cho
/// việc này.
pub(crate) async fn visit(ctx: &Ctx, path: &str) -> Result<Ctx, ApiError> {
    let root = place::expand(path)?;
    let space = match ctx.app.space_at(&root) {
        Some(space) => space,
        None => {
            let files = read(root).await?;
            Space::quiet(&ctx.app, local_id(ctx.db(), &files)?, files)?
        }
    };
    Ok(Ctx {
        app: ctx.app.clone(),
        space: Some(space),
        monitor: ctx.monitor.clone(),
    })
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
        old.sockets.close_all();
    }
    ctx.app.add_space(space.clone());
    if old.is_some() {
        ctx.app.emit(Some(id), AppEvent::WorkspaceMoved { path });
    }
    Ok(space)
}

/// Phần đầu của workspace mang ID đó ở thư mục này. `None` khi nó không còn ở đây; lỗi là file còn
/// đó mà không đọc được, ví dụ sau khi Git gộp bị xung đột.
pub(super) fn manifest_at(root: &Path, id: &str) -> Result<Option<Manifest>, StoreError> {
    if !Workspace::is_workspace(root) {
        return Ok(None);
    }
    let found = Workspace::read_manifest(root)?;
    Ok(Some(found).filter(|found| found.id.is_empty() || found.id == id))
}

pub(super) fn holds(root: &Path, id: &str) -> bool {
    matches!(manifest_at(root, id), Ok(Some(_)))
}

pub(super) fn is_gone(root: &Path, id: &str) -> bool {
    matches!(manifest_at(root, id), Ok(None))
}

/// Chỉ đụng tới cả thư mục khi biết chắc nó đúng là workspace này.
pub(super) fn require(root: &Path, id: &str) -> Result<(), ApiError> {
    match manifest_at(root, id)? {
        Some(_) => Ok(()),
        None => Err(ApiError::not_found(format!(
            "cannot find the directory {}",
            root.display()
        ))),
    }
}
