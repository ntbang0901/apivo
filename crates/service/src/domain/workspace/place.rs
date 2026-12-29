//! The workspace directory: preview, suggest, locate again and move.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use apivo_core::{COMMAND, OLD_NAME};
use apivo_shared::workspace::holds_home;
use apivo_store::Workspace;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    entry::{holds, real, require, settle},
    known::{self, row},
    read, scratch,
};
use crate::{ApiError, AppEvent, ctx::Ctx, space::Space};

/// Users often pick the parent, so look this many levels inside.
const DEPTH: usize = 2;

/// The path the user typed. `~` is their home directory.
pub(crate) fn expand(text: &str) -> Result<PathBuf, ApiError> {
    let text = text.trim();
    let path = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            home()?.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(text),
    };
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(ApiError::invalid(
            "the path must start from the drive root or from ~",
        ))
    }
}

fn home() -> Result<PathBuf, ApiError> {
    env::home_dir()
        .filter(|home| home.is_absolute())
        .ok_or_else(|| ApiError::refused("your home directory is unknown"))
}

#[derive(Deserialize, TS)]
pub(crate) struct FolderPath {
    pub path: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FolderInfo {
    /// The full path of what was asked.
    path: String,
    exists: bool,
    is_workspace: bool,
    /// Other files are inside. A workspace can still be created, for example in a code repository.
    has_files: bool,
    /// The nearest workspace containing this directory.
    inside: Option<String>,
}

pub(super) async fn inspect(_: Ctx, params: FolderPath) -> Result<FolderInfo, ApiError> {
    let path = expand(&params.path)?;
    Ok(tokio::task::spawn_blocking(move || FolderInfo {
        exists: path.is_dir(),
        is_workspace: Workspace::is_workspace(&path),
        has_files: !is_empty(&path),
        inside: path
            .ancestors()
            .skip(1)
            .find(|dir| Workspace::is_workspace(dir))
            .map(|dir| dir.display().to_string()),
        path: path.display().to_string(),
    })
    .await?)
}

/// A workspace right in the home directory would swallow every other directory in it.
pub(crate) fn refuse_home(root: &Path) -> Result<(), ApiError> {
    if holds_home(root) {
        return Err(ApiError::refused(
            "this folder holds all your other files. Choose or create a folder inside it",
        ));
    }
    Ok(())
}

/// A directory that does not exist counts as empty.
pub(super) fn is_empty(path: &Path) -> bool {
    path.read_dir()
        .map_or(!path.exists(), |mut entries| entries.next().is_none())
}

#[derive(Deserialize, TS)]
pub(crate) struct NameForFolder {
    name: String,
}

/// Where workspaces are suggested to go: `~/apivo`, or the folder of the earlier name for someone
/// who already keeps them there.
pub(crate) fn usual_folder(home: &Path) -> PathBuf {
    let (current, earlier) = (home.join(COMMAND), home.join(OLD_NAME));
    if !current.is_dir() && earlier.is_dir() {
        earlier
    } else {
        current
    }
}

/// An empty directory in the usual folder, named after the workspace.
pub(super) async fn suggest(_: Ctx, params: NameForFolder) -> Result<String, ApiError> {
    let base = usual_folder(&home()?);
    let name = Workspace::folder_name(&params.name);
    let path = (1..1000)
        .map(|number| match number {
            1 => base.join(&name),
            _ => base.join(format!("{name}-{number}")),
        })
        .find(|path| is_empty(path));
    Ok(path.unwrap_or(base).display().to_string())
}

#[derive(Deserialize, TS)]
pub(crate) struct PlaceWorkspace {
    id: String,
    path: String,
}

/// The user moved the directory and points the app at the new place.
pub(super) async fn locate(ctx: Ctx, params: PlaceWorkspace) -> Result<String, ApiError> {
    let row = row(&ctx, &params.id)?;
    let chosen = expand(&params.path)?;
    let manifest = row.manifest.clone();
    let found = tokio::task::spawn_blocking(move || find(&chosen, &manifest)).await??;
    settle_at(&ctx, &row.id, found).await
}

fn find(chosen: &Path, manifest: &str) -> Result<PathBuf, ApiError> {
    if !chosen.is_dir() {
        let shown = chosen.display();
        return Err(ApiError::not_found(format!(
            "cannot find the folder {shown}"
        )));
    }
    let mut level = vec![chosen.to_owned()];
    let mut stranger = None;
    for depth in 0..=DEPTH {
        for dir in &level {
            if holds(dir, manifest) {
                return Ok(dir.clone());
            }
            if depth == 0 && Workspace::is_workspace(dir) {
                stranger = Workspace::read_manifest(dir).ok().map(|found| found.name);
            }
        }
        level = level.iter().flat_map(|dir| children(dir)).collect();
    }
    Err(ApiError::refused(match stranger {
        Some(name) => format!("this folder belongs to another workspace named \"{name}\""),
        None => "this workspace was not found in the chosen folder".into(),
    }))
}

pub(super) fn children(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<_> = entries
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

/// Records the new place and moves windows with this workspace open to it.
pub(super) async fn settle_at(ctx: &Ctx, id: &str, root: PathBuf) -> Result<String, ApiError> {
    let path = root.display().to_string();
    if ctx.app.space(id).is_some() {
        let space = settle(ctx, id.to_owned(), read(root).await?)?;
        ctx.app.sync().opened(&ctx.app, &space);
    }
    ctx.db().place_workspace(id, &path)?;
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    Ok(path)
}

/// Moves the whole directory.
pub(super) async fn relocate(ctx: Ctx, params: PlaceWorkspace) -> Result<String, ApiError> {
    let row = known::row(&ctx, &params.id)?;
    scratch::refuse(&ctx, &row.path)?;
    let from = PathBuf::from(&row.path);
    let to = expand(&params.path)?;
    require(&from, &row.manifest)?;
    if let Some(reason) = precious(&ctx, &from)? {
        return Err(ApiError::refused(reason));
    }
    let space = ctx.app.space(&row.id);
    let target = to.clone();
    tokio::task::spawn_blocking(move || carry(space.as_ref(), &from, &target)).await??;
    settle_at(&ctx, &row.id, to).await
}

fn carry(space: Option<&Arc<Space>>, from: &Path, to: &Path) -> Result<(), ApiError> {
    if !is_empty(to) {
        return Err(ApiError::refused(format!(
            "{} already has files in it. Choose a folder that is empty or does not exist",
            to.display()
        )));
    }
    // Check before creating parents, so no stray directory is left inside the workspace itself.
    let parent = to.parent().unwrap_or(to);
    let ancestor = parent.ancestors().find(|dir| dir.exists());
    if ancestor.is_some_and(|dir| real(dir).starts_with(real(from))) {
        return Err(ApiError::refused("a folder cannot be moved into itself"));
    }
    move_folder(space, from, to).map_err(|error| not_moved(&error))
}

/// Renames the directory to an empty or missing place.
pub(super) fn move_folder(space: Option<&Arc<Space>>, from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    if to.exists() {
        fs::remove_dir(to)?;
    }
    match space {
        Some(space) => space.move_away(|| fs::rename(from, to)),
        None => fs::rename(from, to),
    }
}

pub(super) fn not_moved(error: &io::Error) -> ApiError {
    ApiError::refused(match error.kind() {
        io::ErrorKind::CrossesDevices => "the new location is on another drive, so the folder \
                                          cannot be moved there directly. Copy it there yourself, \
                                          then press \"Locate folder\""
            .to_owned(),
        io::ErrorKind::PermissionDenied => {
            "you do not have permission to move the folder there. Choose a folder you can write \
             to"
            .to_owned()
        }
        _ => format!("could not move the folder: {error}"),
    })
}

/// Why the whole directory must not be touched: it holds other important things of the user.
pub(super) fn precious(ctx: &Ctx, root: &Path) -> Result<Option<String>, ApiError> {
    let root = real(root);
    let holds = |path: &Path| real(path).starts_with(&root);
    if home().is_ok_and(|home| holds(&home)) || holds(ctx.app.data_dir()) {
        return Ok(Some("this folder contains your home directory".into()));
    }
    let others = ctx.db().workspaces()?;
    let inner = others.iter().find(|row| {
        let path = Path::new(&row.path);
        real(path) != root && holds(path) && Workspace::is_workspace(path)
    });
    Ok(inner.map(|row| format!("this folder also contains the workspace \"{}\"", row.name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_never_swallows_the_home_folder() {
        let home = home().unwrap();
        assert!(refuse_home(&home).is_err());
        assert!(refuse_home(Path::new("/")).is_err());
        assert!(refuse_home(&home.join("apivo/kho")).is_ok());
    }

    #[test]
    fn a_folder_we_may_not_write_to_is_explained_without_system_words() {
        let shown = not_moved(&io::ErrorKind::PermissionDenied.into()).message;
        assert!(shown.contains("permission"), "{shown}");
        assert!(!shown.contains("denied"), "{shown}");
    }
}
