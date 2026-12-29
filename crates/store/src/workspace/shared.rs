//! Files outside the tree that the whole team shares: gRPC definitions, dataset data files, files
//! shared by mocks and the dismiss list of the secret scan. Their paths are the same on every
//! machine.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use super::{StoreError, Workspace, disk, raw_text::put_bytes};

/// Folders holding shared files, relative to the workspace root, sorted by name.
pub const SHARED_DIRS: [&str; 3] = ["datasets/files", "mocks/_lib", "proto"];
/// The list of places already reviewed and let through by the secret scan.
pub const SHARED_FILE: &str = ".s1post-scan";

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
    if path == SHARED_FILE {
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
        if fs::symlink_metadata(self.root.join(SHARED_FILE)).is_ok_and(|meta| meta.is_file()) {
            found.push(SHARED_FILE.to_owned());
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

    pub fn write_shared(&mut self, path: &str, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let target = self.shared_file(path)?;
        self.match_case(path)?;
        if let Some(dir) = target.parent() {
            disk::make_dir(dir)?;
        }
        put_bytes(&target, bytes)?;
        Ok(target)
    }

    /// When the sending machine changes the letter case of part of a path, change it here too. A
    /// case-insensitive disk would keep the old name, and the two machines would keep sending each
    /// other their own.
    fn match_case(&self, path: &str) -> Result<(), StoreError> {
        let mut at = self.root.clone();
        for part in path.split('/') {
            let wanted = part.to_lowercase();
            let other = fs::read_dir(&at).ok().and_then(|entries| {
                let mut names =
                    entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
                let mut same = None;
                for name in &mut names {
                    if name == part {
                        return None;
                    }
                    if name.to_lowercase() == wanted {
                        same = Some(name);
                    }
                }
                same
            });
            if let Some(other) = other {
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

    pub fn remove_shared(&mut self, path: &str) -> Result<(), StoreError> {
        let target = self.shared_file(path)?;
        match fs::remove_file(&target) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(disk::at(&target)(error)),
            _ => Ok(()),
        }
    }
}
