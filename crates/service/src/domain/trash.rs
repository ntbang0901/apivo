//! The trash of all workspaces on this machine.

mod restore;

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

use s1post_local::{TrashEntry, now};
use s1post_store::{Doc, Kind, Place, Removed, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, App, AppEvent,
    ctx::Ctx,
    domain::{monitor, workspace::TreeNode},
    route::{Nothing, Route},
};

use s1post_shared::trash as shared;
use s1post_shared::trash::Origin;
pub(crate) use s1post_shared::trash::{Thrown, TrashReason, throw};

pub(crate) use restore::bring_back;

pub(crate) const DAY: i64 = 24 * 60 * 60 * 1000;

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
        Route::new("trash.list", list),
        Route::new("trash.peek", peek),
        Route::new("trash.read", read),
        Route::new("trash.purge", purge),
    ];
    routes.extend(restore::routes());
    routes
}

/// [`throw`] for things sync removes rather than the user.
pub(crate) fn throw_away(
    files: &mut Workspace,
    id: &str,
    folder: &std::path::Path,
    reason: &TrashReason,
) -> (Vec<Thrown>, Option<StoreError>) {
    let (mut thrown, error) = throw(files, &[id.to_owned()], folder);
    for one in &mut thrown {
        one.origin.reason = Some(reason.clone());
    }
    (thrown, error)
}

/// IDs of everything the app itself removed from this workspace, contents included.
pub(crate) fn removed_here(app: &App, workspace: &str) -> Result<HashSet<String>, ApiError> {
    let mut ids = HashSet::new();
    for entry in app.db().trash()? {
        let origin: Origin = serde_json::from_value(entry.origin.clone())?;
        if entry.workspace != workspace || origin.reason.is_some() {
            continue;
        }
        ids.extend(ids_in(&entry, &origin));
    }
    Ok(ids)
}

/// IDs of a deleted item and everything in it.
fn ids_in(entry: &TrashEntry, origin: &Origin) -> Vec<String> {
    let mut ids = vec![origin.item.clone()];
    if origin.inside > 0 {
        let inside = Workspace::peek(&removed(entry, origin));
        ids.extend(
            inside
                .iter()
                .flat_map(|files| files.entries().map(|one| one.id.clone())),
        );
    }
    ids
}

/// Where the current workspace's deleted files go.
pub(crate) fn folder(ctx: &Ctx) -> Result<PathBuf, ApiError> {
    Ok(shared::folder(ctx.app.data_dir(), &ctx.space()?.id))
}

/// Records just deleted items. Returns their trash IDs.
pub(crate) fn remember(ctx: &Ctx, thrown: &[Thrown]) -> Result<Vec<String>, ApiError> {
    let ids = record(ctx, thrown)?;
    announce(&ctx.app);
    Ok(ids)
}

/// Like [`remember`], but the caller deletes more and tells the windows when done.
pub(crate) fn record(ctx: &Ctx, thrown: &[Thrown]) -> Result<Vec<String>, ApiError> {
    Ok(shared::record(ctx.db(), &ctx.space()?.id, thrown)?)
}

/// The trash is shared, so every window must know.
pub(crate) fn announce(app: &App) {
    app.emit(None, AppEvent::TrashChanged);
}

/// One deleted thing.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct TrashItem {
    id: String,
    /// The item's ID when in the tree.
    item: String,
    kind: Kind,
    name: String,
    /// Requests only.
    method: Option<String>,
    removed_at: i64,
    /// When it is purged. `null` when kept forever.
    expires_at: Option<i64>,
    /// Items inside.
    inside: usize,
    /// Names of the levels that held it, collection first.
    trail: Vec<String>,
    /// ID of its direct parent.
    parent: Option<String>,
    workspace: String,
    workspace_name: String,
    /// `null` when the workspace directory is gone.
    workspace_path: Option<String>,
    /// `null` when the user deleted it on this machine.
    reason: Option<TrashReason>,
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<TrashItem>, ApiError> {
    let days = i64::from(ctx.app.settings().trash_days);
    let workspaces = ctx.db().workspaces()?;
    let mut paths: HashMap<String, Option<PathBuf>> = HashMap::new();
    let mut items = vec![];
    for entry in ctx.db().trash()? {
        let origin: Origin = serde_json::from_value(entry.origin)?;
        let known = workspaces.iter().find(|known| known.id == entry.workspace);
        let path = paths.entry(entry.workspace.clone()).or_insert_with(|| {
            // The workspace may have moved, so the last opened place beats the place at deletion.
            let last = known.map(|known| PathBuf::from(&known.path));
            let places = [last, origin.workspace_path.clone()];
            let mut places = places.into_iter().flatten();
            places.find(|path| Workspace::is_workspace(path))
        });
        items.push(TrashItem {
            id: entry.id,
            item: origin.item,
            kind: origin.kind,
            name: entry.name,
            method: origin.method,
            removed_at: entry.removed_at,
            expires_at: (days > 0).then(|| entry.removed_at + days * DAY),
            inside: origin.inside,
            trail: origin.trail,
            parent: origin.parent,
            workspace: entry.workspace,
            workspace_name: known.map_or(origin.workspace_name, |known| known.name.clone()),
            workspace_path: path.as_ref().map(|path| path.display().to_string()),
            reason: origin.reason,
        });
    }
    Ok(items)
}

#[derive(Deserialize, TS)]
struct TrashId {
    id: String,
}

/// What is inside a deleted thing, to preview before restoring.
#[derive(Serialize, TS)]
struct TrashContent {
    /// ID of the outermost item.
    root: String,
    nodes: Vec<TreeNode>,
}

async fn peek(ctx: Ctx, params: TrashId) -> Result<TrashContent, ApiError> {
    look(&ctx, &params.id, |files| {
        let root = files.collections().first().cloned().unwrap_or_default();
        let mut nodes = vec![];
        let mut waiting = vec![root.clone()];
        while let Some(id) = waiting.pop() {
            let entry = files.get(&id)?;
            waiting.extend(entry.children.iter().rev().cloned());
            nodes.push(TreeNode::of(entry));
        }
        Ok(TrashContent { root, nodes })
    })
    .await
}

#[derive(Deserialize, TS)]
struct ReadTrash {
    id: String,
    /// An item inside it.
    item: String,
}

async fn read(ctx: Ctx, params: ReadTrash) -> Result<Doc, ApiError> {
    look(&ctx, &params.id, move |files| {
        let entry = files.get(&params.item)?;
        match &entry.problem {
            Some(problem) => Err(StoreError::Broken(problem.message.clone())),
            None => Ok(entry.doc.as_ref().clone()),
        }
    })
    .await
}

async fn look<T: Send + 'static>(
    ctx: &Ctx,
    id: &str,
    work: impl FnOnce(&Workspace) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, ApiError> {
    let (entry, origin) = find(&ctx.app, id)?;
    let removed = removed(&entry, &origin);
    let done = tokio::task::spawn_blocking(move || work(&Workspace::peek(&removed)?)).await?;
    Ok(done?)
}

fn removed(entry: &TrashEntry, origin: &Origin) -> Removed {
    Removed {
        id: origin.item.clone(),
        kind: origin.kind,
        name: entry.name.clone(),
        place: Place {
            parent: origin.parent.clone(),
            index: origin.index,
        },
        path: origin.path.clone(),
        detached: 0,
    }
}

#[derive(Deserialize, TS)]
struct PurgeItems {
    ids: Vec<String>,
}

/// Permanently deleted.
async fn purge(ctx: Ctx, params: PurgeItems) -> Result<(), ApiError> {
    let app = ctx.app.clone();
    let done = tokio::task::spawn_blocking(move || {
        let result = params.ids.iter().try_for_each(|id| discard(&app, id));
        announce(&app);
        result
    });
    done.await?
}

/// Purges things past the user's retention. What cannot be purged waits.
pub(crate) fn sweep(app: &App) {
    let days = i64::from(app.settings().trash_days);
    if days == 0 {
        return;
    }
    let app = app.clone();
    tokio::task::spawn_blocking(move || {
        let oldest = now() - days * DAY;
        // Deleted monitors share the trash retention.
        let _ = monitor::purge(&app, oldest);
        let entries = app.db().trash().unwrap_or_default();
        let old = entries.iter().filter(|entry| entry.removed_at < oldest);
        let gone = old.filter(|entry| discard(&app, &entry.id).is_ok()).count();
        if gone > 0 {
            announce(&app);
        }
    });
}

fn find(app: &App, id: &str) -> Result<(TrashEntry, Origin), ApiError> {
    let entry = app
        .db()
        .trash_entry(id)?
        .ok_or_else(|| ApiError::not_found("this item is no longer in the trash"))?;
    let origin = serde_json::from_value(entry.origin.clone())?;
    Ok((entry, origin))
}

/// Each deletion has its own directory in the trash.
fn own_dir(app: &App, origin: &Origin) -> Option<PathBuf> {
    let trash = app.data_dir().join("trash");
    let dir = origin.path.parent()?;
    let is_own =
        dir.starts_with(&trash) && dir.components().count() > trash.components().count() + 1;
    is_own.then(|| dir.to_owned())
}

fn discard(app: &App, id: &str) -> Result<(), ApiError> {
    let (entry, origin) = find(app, id)?;
    // If sync has not sent the deletion, remember the user deleted it after the mark here is gone.
    if origin.reason.is_none() {
        app.sync().purged(&entry.workspace, ids_in(&entry, &origin));
    }
    if let Some(dir) = own_dir(app, &origin) {
        match fs::remove_dir_all(dir) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(ApiError::refused(format!("could not delete: {error}")));
            }
            _ => {}
        }
    }
    app.db().remove_trash(id)?;
    forget_values(app, &entry, &origin)
}

/// Purging a variable scope also removes its local and secret values.
fn forget_values(app: &App, entry: &TrashEntry, origin: &Origin) -> Result<(), ApiError> {
    if !matches!(origin.kind, Kind::Collection | Kind::Environment) {
        return Ok(());
    }
    let same = |other: &TrashEntry| {
        other.workspace == entry.workspace && other.origin["item"] == origin.item.as_str()
    };
    // The item may be back from Git with the same ID, and then its values are still in use.
    let is_live = app.space(&entry.workspace).is_some_and(|space| {
        space
            .edit(app, |files| files.get(&origin.item).map(drop))
            .is_ok()
    });
    if is_live || app.db().trash()?.iter().any(same) {
        return Ok(());
    }
    app.db().forget_scope(&entry.workspace, &origin.item)?;
    let owner = crate::values::secret_owner(&entry.workspace, &origin.item);
    Ok(app.db().remove_secrets(&owner)?)
}
