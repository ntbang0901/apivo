//! Files outside the tree that the whole team shares: gRPC definitions, dataset data files, files
//! shared by mocks and the dismiss list of the secret scan. Their paths are the same on every
//! machine.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use super::{EARLIER_MANIFEST, StoreError, Workspace, disk, manifest_in, raw_text::put_bytes};

/// Folders holding shared files, relative to the workspace root, sorted by name.
pub const SHARED_DIRS: [&str; 3] = ["datasets/files", "mocks/_lib", "proto"];
/// The list of places already reviewed and let through by the secret scan.
pub const SHARED_FILE: &str = ".apivo-scan";
/// The list in a workspace made under the earlier name.
pub const EARLIER_SHARED_FILE: &str = ".s1post-scan";

/// The name under which the workspace in `root` keeps the list: it follows the manifest, so a team
/// still on the earlier version goes on sharing one list.
pub fn shared_file_in(root: &Path) -> &'static str {
    if manifest_in(root) == EARLIER_MANIFEST {
        EARLIER_SHARED_FILE
    } else {
        SHARED_FILE
    }
}

/// A part of a path from another machine that may be written: not hidden, not leaving the folder
/// holding it, openable on Windows too.
pub(super) fn is_plain_part(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && !part.contains(['\\', ':'])
        && !part.chars().any(char::is_control)
}

/// Whether `path` (relative to the workspace root, separated by `/`) is a shared file that may be
/// written. The path can come from the server, so it must lie inside one of the [`SHARED_DIRS`].
pub fn is_shared_path(path: &str) -> bool {
    if path == SHARED_FILE || path == EARLIER_SHARED_FILE {
        return true;
    }
    let ends = |endings: &[&str]| endings.iter().any(|end| path.ends_with(end));
    SHARED_DIRS.iter().any(|dir| {
        let inside = path
            .strip_prefix(dir)
            .and_then(|rest| rest.strip_prefix('/'));
        let allowed = match *dir {
            "proto" => ends(&[".proto", ".protoset", ".pb"]),
            "mocks/_lib" => ends(&[".js", ".json", ".csv"]),
            _ => true,
        };
        allowed && inside.is_some_and(|rest| rest.split('/').all(is_plain_part))
    })
}

fn refused(path: &str) -> StoreError {
    StoreError::Refused(format!("could not write the file {path}"))
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

/// `path` under `root`, `None` when there is a symlink on the way: it could point outside.
pub(super) fn without_links(root: &Path, path: &str) -> Option<PathBuf> {
    let mut at = root.to_owned();
    for part in path.split('/') {
        at.push(part);
        if is_link(&at) {
            return None;
        }
    }
    Some(at)
}

/// The name in `dir` that differs from `part` only in letter case, when `part` itself is not there.
fn other_case(dir: &Path, part: &str) -> Option<String> {
    let wanted = part.to_lowercase();
    let mut same = None;
    for entry in fs::read_dir(dir).ok()? {
        let Some(name) = entry
            .ok()
            .and_then(|one| one.file_name().into_string().ok())
        else {
            continue;
        };
        if name == part {
            return None;
        }
        if name.to_lowercase() == wanted {
            same = Some(name);
        }
    }
    same
}

/// When the sending machine changes the letter case of part of a path, change it here too. A
/// case-insensitive disk would keep the old name, and the two machines would keep sending each other
/// their own.
pub(super) fn match_case(root: &Path, path: &str) -> Result<(), StoreError> {
    let mut at = root.to_owned();
    for part in path.split('/') {
        if let Some(other) = other_case(&at, part) {
            let old = at.join(other);
            // The caller only looked for links under the new name.
            if is_link(&old) {
                return Err(refused(path));
            }
            disk::relocate(&old, &at.join(part))?;
        }
        at.push(part);
    }
    Ok(())
}

fn is_empty_dir(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

fn walk(dir: &Path, name: &str, found: &mut Vec<String>) -> Result<(), StoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(disk::at(dir)(error)),
    };
    for entry in entries {
        let entry = entry.map_err(disk::at(dir))?;
        let kind = entry.file_type().map_err(disk::at(dir))?;
        let Ok(part) = entry.file_name().into_string() else {
            continue;
        };
        let child = format!("{name}/{part}");
        if kind.is_dir() && !part.starts_with('.') {
            walk(&entry.path(), &child, found)?;
        } else if kind.is_file() && is_shared_path(&child) {
            found.push(child);
        }
    }
    Ok(())
}

impl Workspace {
    /// Paths of every shared file, in name order.
    pub fn shared_files(&self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        for name in [SHARED_FILE, EARLIER_SHARED_FILE] {
            if fs::symlink_metadata(self.root.join(name)).is_ok_and(|meta| meta.is_file()) {
                found.push(name.to_owned());
            }
        }
        for dir in SHARED_DIRS {
            if let Some(top) = without_links(&self.root, dir) {
                walk(&top, dir, &mut found)?;
            }
        }
        found.sort();
        Ok(found)
    }

    /// Where a shared file sits on disk. Fails when the path is unsafe.
    pub fn shared_file(&self, path: &str) -> Result<PathBuf, StoreError> {
        is_shared_path(path)
            .then(|| without_links(&self.root, path))
            .flatten()
            .ok_or_else(|| refused(path))
    }

    /// Whether what is on disk now leaves room for this shared file: no symlink on the way, no file
    /// where a folder is needed, nothing inside a folder of the same name.
    pub fn has_room_for_shared(&self, path: &str) -> bool {
        let mut at = self.root.clone();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            let name = other_case(&at, part);
            at.push(name.as_deref().unwrap_or(part));
            let Ok(meta) = fs::symlink_metadata(&at) else {
                return true;
            };
            let fits = match parts.peek() {
                Some(_) => meta.is_dir(),
                None => meta.is_file() || is_empty_dir(&at),
            };
            if meta.is_symlink() || !fits {
                return false;
            }
        }
        true
    }

    pub fn write_shared(&mut self, path: &str, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let target = self.shared_file(path)?;
        match_case(&self.root, path)?;
        if let Some(dir) = target.parent() {
            disk::make_dir(dir)?;
        }
        // Left behind when the last file inside was removed.
        if is_empty_dir(&target) {
            fs::remove_dir(&target).map_err(disk::at(&target))?;
        }
        put_bytes(&target, bytes)?;
        Ok(target)
    }

    /// Whether `path` (relative to the workspace root) goes through a symlink. The app does not
    /// follow those, so what is there looks missing although nobody removed it.
    pub fn is_behind_link(&self, path: &Path) -> bool {
        let mut at = self.root.clone();
        path.components().any(|part| {
            at.push(part);
            is_link(&at)
        })
    }

    pub fn remove_shared(&mut self, path: &str) -> Result<(), StoreError> {
        let target = self.shared_file(path)?;
        match fs::remove_file(&target) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(disk::at(&target)(error)),
            _ => Ok(()),
        }
    }
}
