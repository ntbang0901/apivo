//! Removing items from the workspace in a way that can be undone.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use apivo_local::{Db, TrashEntry, now};
use apivo_store::{Doc, Kind, Removed, StoreError, Workspace, new_id};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Error, workspace::folder_in};

#[cfg(target_os = "macos")]
const SYSTEM: (&str, &[&str]) = ("/usr/bin/trash", &["-s"]);
#[cfg(not(target_os = "macos"))]
const SYSTEM: (&str, &[&str]) = ("/usr/bin/gio", &["trash"]);

/// This machine has a trash we can use.
pub fn has_system_bin() -> bool {
    Path::new(SYSTEM.0).exists()
}

/// Moves to the operating system's trash. With `folder`, moves there instead, for tests.
pub fn throw_away(paths: &[PathBuf], folder: Option<&Path>) -> Result<(), Error> {
    let failed = |why: String| Error::refused(format!("could not move to the system trash: {why}"));
    if let Some(folder) = folder {
        let bin = folder.join(new_id());
        fs::create_dir_all(&bin).map_err(|error| failed(error.to_string()))?;
        return paths.iter().try_for_each(|path| {
            let name = path.file_name().unwrap_or_default();
            fs::rename(path, bin.join(name)).map_err(|error| failed(error.to_string()))
        });
    }
    let (program, options) = SYSTEM;
    let done = Command::new(program)
        .args(options)
        .args(paths)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| failed(error.to_string()))?;
    // If the command reports success but the file is still there, it does not count as deleted.
    match paths.iter().find(|path| path.exists()) {
        None if done.status.success() => Ok(()),
        _ => {
            let why = String::from_utf8_lossy(&done.stderr);
            Err(failed(why.trim().to_owned()))
        }
    }
}

/// The trash is outside the workspace, so deleted things are not committed to Git.
pub fn folder(data_dir: &Path, workspace: &str) -> PathBuf {
    folder_in(&data_dir.join("trash"), workspace)
}

/// Records the items just deleted. Returns their IDs in the trash.
pub fn record(db: &Db, workspace: &str, thrown: &[Thrown]) -> Result<Vec<String>, Error> {
    let mut ids = vec![];
    for one in thrown {
        let id = new_id();
        let kind = serde_json::to_value(one.origin.kind)?;
        db.add_trash(&TrashEntry {
            id: id.clone(),
            workspace: workspace.to_owned(),
            removed_at: now(),
            kind: kind.as_str().unwrap_or_default().to_owned(),
            name: one.removed.name.clone(),
            origin: serde_json::to_value(&one.origin)?,
        })?;
        ids.push(id);
    }
    Ok(ids)
}

/// What is needed to put an item back, and to tell the user where it used to be.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    pub item: String,
    pub kind: Kind,
    pub parent: Option<String>,
    pub index: Option<usize>,
    pub path: PathBuf,
    /// Only requests have it.
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub trail: Vec<String>,
    #[serde(default)]
    pub inside: usize,
    #[serde(default)]
    pub workspace_name: String,
    #[serde(default)]
    pub workspace_path: Option<PathBuf>,
    /// Empty means the user deleted it on this machine.
    #[serde(default)]
    pub reason: Option<TrashReason>,
}

/// Why sync put something away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "why", rename_all = "camelCase")]
pub enum TrashReason {
    /// Deleted on the server. `by` is empty when who is unknown.
    Remote { by: String },
    /// No longer allowed to view it.
    Unseen,
}

/// An item that just left the tree and is not recorded in the trash yet.
pub struct Thrown {
    pub removed: Removed,
    pub origin: Origin,
}

/// Moves the items into `folder`. On a failure partway, returns both what was moved and the error.
pub fn throw(
    files: &mut Workspace,
    ids: &[String],
    folder: &Path,
) -> (Vec<Thrown>, Option<StoreError>) {
    let mut thrown = vec![];
    for id in ids {
        let trail = trail(files, id);
        let inside = count(files, id);
        let method = match files.get(id).map(|entry| entry.doc.as_ref()) {
            Ok(Doc::Request(doc)) => Some(doc.method.clone()),
            _ => None,
        };
        match files.remove(id, folder) {
            Ok(removed) => thrown.push(Thrown {
                origin: Origin {
                    item: removed.id.clone(),
                    kind: removed.kind,
                    parent: removed.place.parent.clone(),
                    index: removed.place.index,
                    path: removed.path.clone(),
                    method,
                    trail,
                    inside,
                    workspace_name: files.manifest().name.clone(),
                    workspace_path: Some(files.root().to_owned()),
                    reason: None,
                },
                removed,
            }),
            // An item inside a folder that was just deleted already went with that folder.
            Err(StoreError::NotFound(_)) if !thrown.is_empty() => {}
            Err(error) => return (thrown, Some(error)),
        }
    }
    (thrown, None)
}

/// Names of the containing levels, collection first.
fn trail(files: &Workspace, id: &str) -> Vec<String> {
    let line = files.lineage(id);
    let above = line.iter().skip(1).rev();
    above.map(|entry| entry.doc.name().to_owned()).collect()
}

fn count(files: &Workspace, id: &str) -> usize {
    let mut waiting = vec![id];
    let mut count = 0;
    while let Some(id) = waiting.pop() {
        if let Ok(entry) = files.get(id) {
            count += entry.children.len();
            waiting.extend(entry.children.iter().map(String::as_str));
        }
    }
    count
}
