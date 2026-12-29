//! Entering a workspace: which local data this directory corresponds to.

use std::path::Path;

use apivo_shared::workspace::local_id;
pub(crate) use apivo_shared::workspace::real;
use apivo_store::{Manifest, StoreError, Workspace};

use super::{WorkspaceInfo, place, read};
use crate::{ApiError, AppEvent, ctx::Ctx, domain::trash, space::Space};

/// The real path, so two spellings of one directory are not two places.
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

/// To do work with a workspace in another directory. If open, share it, otherwise open just for
/// this.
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
        agent: None,
    })
}

/// The place shared by every window opening this directory. When the directory moved, windows on
/// the old place are told to reopen.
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

/// The head of the workspace with that ID in this directory. `None` when no longer here; an error
/// means the file is there but unreadable, for example after a Git merge conflict.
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

/// Only touches the whole directory when certain it is this workspace.
pub(super) fn require(root: &Path, id: &str) -> Result<(), ApiError> {
    match manifest_at(root, id)? {
        Some(_) => Ok(()),
        None => Err(ApiError::not_found(format!(
            "cannot find the folder {}",
            root.display()
        ))),
    }
}
