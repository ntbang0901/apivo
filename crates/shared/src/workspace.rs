//! How a workspace is recognized on this machine.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use apivo_local::{Db, DbError, WorkspaceRow};
use apivo_store::{EARLIER_SHARED_FILE, SHARED_FILE, Workspace, id_from};

pub fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// Subfolder of the data folder that holds the app's scratch area.
const SCRATCH: &str = "scratch";

/// The scratch area belongs to the app: it is not listed, and cannot be renamed, moved or deleted.
/// Asking the disk for the real path can take very long on a network drive, so only ask when the
/// text of the path still suggests the scratch area.
pub fn is_scratch(data_dir: &Path, path: &Path) -> bool {
    let folder = data_dir.join(SCRATCH);
    let named = path.components().any(|part| part.as_os_str() == SCRATCH);
    path.starts_with(&folder) || named && real(path).starts_with(real(&folder))
}

/// What the app creates at the workspace root, plus the dismiss list of the secret scan, which
/// `store` does not know about.
pub fn own_paths(root: &Path) -> Vec<PathBuf> {
    let mut own = Workspace::own_paths(root);
    own.extend(
        [SHARED_FILE, EARLIER_SHARED_FILE]
            .map(|name| root.join(name))
            .into_iter()
            .filter(|path| path.exists()),
    );
    own
}

/// This folder contains the user's home folder, so it must not be turned into a workspace or
/// deleted as a whole.
pub fn holds_home(root: &Path) -> bool {
    let home = env::home_dir().filter(|home| home.is_absolute());
    home.is_some_and(|home| real(&home).starts_with(real(root)))
}

/// Whether the app made this ID. The file it stands in may come from anyone, and what is written there
/// could name a place elsewhere on the disk.
fn is_made_here(id: &str) -> bool {
    id.len() == 36
        && id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
}

/// The folder inside `base` that belongs to one workspace. An earlier version may have remembered any
/// ID, so one the app did not make becomes a name derived from it.
pub fn folder_in(base: &Path, id: &str) -> PathBuf {
    match is_made_here(id) {
        true => base.join(id),
        false => base.join(id_from(id)),
    }
}

/// The ID under which this workspace's drafts, history, private values and secrets are stored.
///
/// Usually the ID in the file. A hand-made copy or another worktree of the same repository carries
/// the same ID, but needs its own drafts, history and secret values.
pub fn local_id(db: &Db, files: &Workspace) -> Result<String, DbError> {
    let manifest = &files.manifest().id;
    let root = real(files.root());
    let from_path = || id_from(&format!("{manifest}{}", root.display()));
    let rows = db.workspaces()?;
    let is_same = |row: &&WorkspaceRow| {
        (manifest.is_empty() || row.manifest == *manifest) && real(Path::new(&row.path)) == root
    };
    if let Some(row) = rows.iter().find(is_same) {
        return Ok(row.id.clone());
    }
    if manifest.is_empty() {
        return Ok(from_path());
    }
    let mut twins = rows.iter().filter(|row| row.manifest == *manifest);
    if let Some(moved) = twins.find(|row| is_gone(Path::new(&row.path), manifest)) {
        return Ok(moved.id.clone());
    }
    let taken = rows.iter().any(|row| row.id == *manifest);
    Ok(if taken || !is_made_here(manifest) {
        from_path()
    } else {
        manifest.clone()
    })
}

/// That folder is no longer the workspace with this ID. A file that is there but unreadable does
/// not settle it.
fn is_gone(root: &Path, id: &str) -> bool {
    if !Workspace::is_workspace(root) {
        return true;
    }
    Workspace::read_manifest(root).is_ok_and(|found| !found.id.is_empty() && found.id != id)
}
