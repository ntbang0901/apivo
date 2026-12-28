//! The scratch space: a workspace in the app data directory, to try things before choosing one. It
//! is a workspace like any other, only not listed, renamed, moved or deleted.

use std::path::{Path, PathBuf};

use s1post_local::WorkspaceRow;
use s1post_shared::workspace::is_scratch;
use s1post_store::{Doc, Workspace, new_id};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::{OpenWorkspace, WorkspaceInfo, entry, known, open, read};
use crate::{ApiError, ctx::Ctx, route::Nothing};

/// The name in the file. The UI names it by language.
const NAME: &str = "Scratch space";
const FOLDER: &str = "scratch";

fn folder(ctx: &Ctx) -> PathBuf {
    ctx.app.data_dir().join(FOLDER)
}

pub(crate) fn holds(ctx: &Ctx, path: &Path) -> bool {
    is_scratch(ctx.app.data_dir(), path)
}

pub(super) fn refuse(ctx: &Ctx, path: &str) -> Result<(), ApiError> {
    if holds(ctx, Path::new(path)) {
        return Err(ApiError::refused(
            "this is the scratch space, so this cannot be done here. Create a workspace from it first",
        ));
    }
    Ok(())
}

/// The scratch space in use, `None` until needed. If its file is broken it is still the one in use:
/// opening reports the error, while creating a new one would make everything inside vanish
/// unexplained.
pub(super) fn current(ctx: &Ctx) -> Result<Option<WorkspaceRow>, ApiError> {
    let rows = ctx.db().workspaces()?;
    Ok(rows.into_iter().find(|row| {
        let path = Path::new(&row.path);
        holds(ctx, path) && !entry::is_gone(path, &row.manifest)
    }))
}

/// Opens the scratch space, creating it the first time.
pub(super) async fn enter(ctx: Ctx, _: Nothing) -> Result<WorkspaceInfo, ApiError> {
    let _alone = ctx.app.scratch().lock().await;
    if let Some(row) = current(&ctx)? {
        return open(ctx.clone(), OpenWorkspace { path: row.path }).await;
    }
    let root = folder(&ctx).join(new_id());
    let files = tokio::task::spawn_blocking(move || Workspace::create(root, NAME)).await??;
    entry::enter(&ctx, files)
}

/// What would go along when creating a workspace from the scratch space.
#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScratchContents {
    /// `null` when there is no scratch space.
    path: Option<String>,
    collections: u32,
    mocks: u32,
    /// Including unsaved requests with something in them.
    requests: u32,
    environments: u32,
    datasets: u32,
    header_presets: u32,
    sends: u32,
    /// Unsaved requests and unfinished text.
    drafts: u32,
    /// Something the user made, worth keeping.
    something: bool,
}

pub(super) async fn contents(ctx: Ctx, _: Nothing) -> Result<ScratchContents, ApiError> {
    let Some(row) = current(&ctx)? else {
        return Ok(ScratchContents::default());
    };
    let files = read(PathBuf::from(&row.path)).await?;
    let drafts = ctx.db().drafts(&row.id)?;
    let unsaved = drafts
        .values()
        .filter(|draft| is_unsaved_work(draft))
        .count();
    let saved: u32 = files
        .collections()
        .iter()
        .map(|id| known::requests(&files, id))
        .sum();
    let mut found = ScratchContents {
        path: Some(row.path),
        collections: known::count(files.collections().len()),
        mocks: known::count(files.mocks().len()),
        requests: saved + known::count(unsaved),
        environments: known::count(files.environments().len()),
        datasets: known::count(files.datasets().len()),
        header_presets: known::count(files.manifest().header_presets.len()),
        sends: known::count(ctx.db().history_ids(&row.id)?.len()),
        drafts: known::count(drafts.len()),
        something: false,
    };
    let globals = crate::values::Layer::globals(&files);
    let items = found.collections
        + found.mocks
        + found.requests
        + found.environments
        + found.datasets
        + found.header_presets;
    found.something = items + found.sends > 0 || !globals.variables.is_empty();
    Ok(found)
}

/// Drafts not in the tree that the user typed into, not counting names. A copy just reopened from
/// history is still in history.
fn is_unsaved_work(draft: &Value) -> bool {
    if !draft["saved"].is_null() || draft["copied"] == true {
        return false;
    }
    let read = |doc: &Value| serde_json::from_value::<Doc>(doc.clone());
    let Ok(doc) = read(&draft["doc"]) else {
        return true;
    };
    let blank = read(&draft["blank"]);
    let mut blank = blank.unwrap_or_else(|_| Doc::Request(Box::default()));
    blank.set_name(doc.name());
    doc != blank
}
