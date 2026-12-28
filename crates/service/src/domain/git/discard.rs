//! Discards changes: items return to the last commit, after the current version goes to the trash.

use std::{fs, path::Path};

use s1post_local::ChangeKind;
use s1post_store::{Kind, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    Repo,
    changes::{ChangeAction, Item},
    commit::split,
    company::{self, Drag},
    free_path, with_repo,
};
use crate::{ApiError, ctx::Ctx, domain::trash, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("git.discard", discard)]
}

#[derive(Deserialize, TS)]
struct DiscardChanges {
    keys: Vec<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct DiscardedChanges {
    /// Versions moved to the trash.
    trashed: u32,
}

async fn discard(ctx: Ctx, params: DiscardChanges) -> Result<DiscardedChanges, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        let (found, rest) = split(ctx, &repo, &params.keys)?;
        for item in &found {
            check(item)?;
        }
        let dragged = company::dragged(&repo.root, &found, rest)?;
        // Holds the files throughout, so the app never reads a half-done tree.
        let done = ctx
            .space()?
            .edit_as(&ctx.app, Some(ChangeKind::Restored), |files| {
                files.reload()?;
                let done = put_back(ctx, &repo, files, &found, &dragged);
                files.reload()?;
                Ok(done)
            })?;
        Ok(DiscardedChanges { trashed: done? })
    })
    .await
}

fn check(item: &Item) -> Result<(), ApiError> {
    let name = &item.change.name;
    if item.change.item.is_none() {
        return Err(ApiError::refused(format!(
            "“{name}” is not a workspace item, so the app does not discard its changes"
        )));
    }
    if item.change.broken {
        return Err(ApiError::refused(format!(
            "“{name}” is broken, so the current version cannot be kept in the trash. Fix it first"
        )));
    }
    Ok(())
}

/// Returns how many went to the trash. Every current version is saved before touching files, since
/// file names may have changed hands: the place this item returns to may be another's.
fn put_back(
    ctx: &Ctx,
    repo: &Repo,
    files: &mut Workspace,
    found: &[Item],
    dragged: &[Drag],
) -> Result<u32, ApiError> {
    let (new, known): (Vec<&Item>, Vec<&Item>) = found
        .iter()
        .partition(|item| item.change.action == ChangeAction::Added);
    // A new group holding things moved in from elsewhere waits until they leave.
    let (mixed, plain): (Vec<&Item>, Vec<&Item>) = new
        .into_iter()
        .partition(|item| known.iter().any(|other| company::holds(item, other)));
    let mut gone = copies(files, &known)?;
    gone.extend(ids(&plain));
    let mut trashed = throw(ctx, files, &gone)?;
    let aside = set_aside(repo, dragged)?;
    let mut undo = || -> Result<u32, ApiError> {
        leave(repo, &known)?;
        files.reload()?;
        let thrown = throw(ctx, files, &ids(&mixed))?;
        for items in [&plain, &mixed] {
            let paths = new_paths(items);
            repo.git.unstage(&paths)?;
            paths.iter().for_each(|path| remove_empty(repo, path));
        }
        let old: Vec<&str> = known.iter().filter_map(|item| old_path(item)).collect();
        repo.git.restore(&old)?;
        Ok(thrown)
    };
    let undone = undo();
    // On failure midway, files that only moved along must return to where they are.
    for (hidden, drag) in aside {
        let to = if undone.is_ok() { &drag.to } else { &drag.from };
        arrive(repo, &hidden, to)?;
    }
    trashed += undone?;
    Ok(trashed)
}

fn old_path(item: &Item) -> Option<&str> {
    Some(&item.old.as_ref()?.path)
}

/// Current places the last commit lacks, or that belong to another item.
fn new_paths<'a>(items: &[&'a Item]) -> Vec<&'a str> {
    let moved = items.iter().filter_map(|item| {
        let path = &*item.new.as_ref()?.path;
        (old_path(item) != Some(path)).then_some(path)
    });
    moved.collect()
}

fn ids(items: &[&Item]) -> Vec<String> {
    let found = items.iter().filter_map(|item| item.change.item.clone());
    found.collect()
}

/// The current version becomes a separate item beside the original, to be trashed.
fn copies(files: &mut Workspace, items: &[&Item]) -> Result<Vec<String>, StoreError> {
    let mut copies = vec![];
    for item in items {
        // For renamed or reconfigured collections change history keeps the current version; copying
        // the whole tree is redundant.
        let is_group = matches!(item.change.kind, Some(Kind::Collection | Kind::Folder));
        let Some(id) = &item.change.item else {
            continue;
        };
        let is_worth = !is_group && item.new.is_some() && !item.change.parts.is_empty();
        if is_worth && id != s1post_store::GLOBALS && files.get(id).is_ok() {
            let name = format!("{} (discarded copy)", item.change.name);
            copies.push(files.duplicate(id, &name)?);
        }
    }
    Ok(copies)
}

fn throw(ctx: &Ctx, files: &mut Workspace, ids: &[String]) -> Result<u32, ApiError> {
    let (thrown, failure) = trash::throw(files, ids, &trash::folder(ctx)?);
    if !thrown.is_empty() {
        trash::remember(ctx, &thrown)?;
    }
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(u32::try_from(thrown.len()).unwrap_or(u32::MAX)),
    }
}

/// Leave the new place. Its content is already saved.
fn leave(repo: &Repo, items: &[&Item]) -> Result<(), ApiError> {
    let gone = new_paths(items);
    repo.git.unstage(&gone)?;
    for path in gone {
        let _ = fs::remove_file(repo.root.join(path));
        remove_empty(repo, path);
    }
    Ok(())
}

/// Moves along-files to a temporary place, so both new and old places are free.
fn set_aside<'a>(repo: &Repo, dragged: &'a [Drag]) -> Result<Vec<(String, &'a Drag)>, ApiError> {
    let from: Vec<&str> = dragged.iter().map(|drag| &*drag.from).collect();
    repo.git.unstage(&from)?;
    let mut aside: Vec<(String, &Drag)> = vec![];
    for drag in dragged {
        let hidden = format!(".s1post-{}", s1post_store::new_id());
        if let Err(error) = carry(&repo.root, &drag.from, &hidden) {
            for (hidden, drag) in aside {
                arrive(repo, &hidden, &drag.from)?;
            }
            return Err(error);
        }
        aside.push((hidden, drag));
    }
    for drag in dragged {
        remove_empty(repo, &drag.from);
    }
    Ok(aside)
}

fn arrive(repo: &Repo, hidden: &str, to: &str) -> Result<(), ApiError> {
    if repo.root.join(to).exists() {
        carry(&repo.root, hidden, &free_path(&repo.root, to))
    } else {
        carry(&repo.root, hidden, to)
    }
}

fn carry(root: &Path, from: &str, to: &str) -> Result<(), ApiError> {
    let target = root.join(to);
    target
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::rename(root.join(from), &target))
        .map_err(|error| ApiError::refused(format!("could not move {from}: {error}")))
}

/// Removes emptied directories.
fn remove_empty(repo: &Repo, path: &str) {
    let mut at = repo.root.join(path);
    while at.pop() && at != repo.root && fs::remove_dir(&at).is_ok() {}
}
