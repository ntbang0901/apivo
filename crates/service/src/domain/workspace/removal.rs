//! Deleting a workspace: the directory goes to the OS trash, local data is deleted for good.

use s1post_git::Git;
use std::{fs, path::PathBuf};

use s1post_local::LocalData;
use s1post_shared::{
    trash::{has_system_bin, throw_away},
    workspace::own_paths,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    entry::{real, require},
    git,
    known::{WorkspaceId, row},
    place::precious,
    scratch,
};
use crate::{ApiError, AppEvent, ctx::Ctx, domain::trash};

/// Files that usually come with a standalone workspace, not the user's other work.
const COMPANIONS: [&str; 4] = [".gitattributes", ".gitignore", "LICENSE", "README.md"];
/// `.git` is mentioned separately; the other file is made by Finder.
const HIDDEN: [&str; 2] = [".git", ".DS_Store"];

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemovalPlan {
    path: String,
    /// Root entries the app creates.
    entries: Vec<String>,
    /// Attached files, only removed when the whole directory is.
    companions: Vec<String>,
    /// Other root entries. Present means they are kept by default.
    others: Vec<String>,
    /// Why the whole directory cannot be deleted, only `entries`.
    only_entries: Option<String>,
    /// This directory is itself a Git repository, so commit history goes with it.
    has_history: bool,
    /// Uncommitted files.
    changes: Option<u32>,
    data: LocalData,
    /// This machine has a trash the app can use.
    can_trash: bool,
}

pub(super) async fn removal(ctx: Ctx, params: WorkspaceId) -> Result<RemovalPlan, ApiError> {
    let row = row(&ctx, &params.id)?;
    scratch::refuse(&ctx, &row.path)?;
    let root = PathBuf::from(&row.path);
    require(&root, &row.manifest)?;
    let own = names(&own_paths(&root));
    let mut rest: Vec<String> = fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !own.contains(name) && !HIDDEN.contains(&name.as_str()))
        .collect();
    rest.sort();
    let (companions, others): (Vec<_>, Vec<_>) = rest
        .into_iter()
        .partition(|name| COMPANIONS.contains(&name.as_str()));
    let repo = Git::repo_of(&root);
    let only_entries = match precious(&ctx, &root)? {
        Some(reason) => Some(reason),
        None if repo.is_some() && !others.is_empty() => {
            Some("this directory is in a Git repository with other files".into())
        }
        None => None,
    };
    let asked = root.clone();
    let changes = tokio::task::spawn_blocking(move || git::changes(&asked)).await?;
    Ok(RemovalPlan {
        path: row.path,
        entries: own,
        companions,
        others,
        only_entries,
        has_history: repo.is_some_and(|repo| repo == root),
        changes,
        data: ctx.db().local_data(&row.id)?,
        can_trash: ctx.app.trash().is_some() || has_system_bin(),
    })
}

fn names(paths: &[PathBuf]) -> Vec<String> {
    let names = paths.iter().filter_map(|path| path.file_name());
    names
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

#[derive(Deserialize, TS)]
pub(crate) struct RemoveWorkspace {
    id: String,
    /// Delete the whole directory, or only what the app created.
    whole: bool,
}

pub(super) async fn remove(ctx: Ctx, params: RemoveWorkspace) -> Result<(), ApiError> {
    // Check again, since the directory may differ from when the user read the question.
    let id = WorkspaceId {
        id: params.id.clone(),
    };
    let plan = removal(ctx.clone(), id).await?;
    if let Some(reason) = plan.only_entries.filter(|_| params.whole) {
        return Err(ApiError::refused(format!(
            "cannot delete the whole directory: {reason}"
        )));
    }
    let root = PathBuf::from(&plan.path);
    let targets = if params.whole {
        vec![real(&root)]
    } else {
        own_paths(&root)
    };
    let space = ctx.app.space(&params.id);
    let trash = ctx.app.trash().cloned();
    tokio::task::spawn_blocking(move || {
        let work = || throw_away(&targets, trash.as_deref()).map_err(ApiError::from);
        space.map_or_else(work, |space| space.hold(work))
    })
    .await??;
    // The directory is safely in the trash before local data is deleted, since that cannot be
    // recovered.
    ctx.app.close_space(&params.id);
    ctx.db().erase_workspace(&params.id)?;
    let _ = fs::remove_dir_all(ctx.app.data_dir().join("trash").join(&params.id));
    ctx.app.emit(Some(params.id), AppEvent::WorkspaceRemoved);
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    trash::announce(&ctx.app);
    Ok(())
}
