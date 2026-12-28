//! Imported files follow the chosen file, so the workspace copy compiles as it did.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Mutex,
};

use s1post_grpc::Schema;

use super::{
    disk::Disk,
    files::{Picked, bounded, clean},
};
use crate::ApiError;

#[derive(Default)]
pub(super) struct Around {
    /// Imported files the user did not choose, named as the `import` line calls them.
    pub files: Vec<(String, Vec<u8>)>,
    /// Some `import` lines are relative to the copied directory root, not the chosen directory.
    pub from_top: bool,
}

/// Finds imports around where `picked` was, and renames explicitly chosen files the way other files
/// call them, so no file needs two places.
pub(super) fn imports(picked: &mut [Picked]) -> Result<Around, ApiError> {
    let text = |path: &PathBuf| path.to_string_lossy().replace('\\', "/");
    let protos: Vec<String> = picked
        .iter()
        .filter(|file| file.name.ends_with(".proto"))
        .map(|file| text(&file.path))
        .collect();
    if protos.is_empty() {
        return Ok(Around::default());
    }
    // Paths here are all absolute, so the root has no effect.
    let disk = Disk {
        root: PathBuf::new(),
        seen: Mutex::default(),
    };
    let used = Schema::files_used(&disk, &protos, &[]);
    let names: HashMap<&str, &str> = used
        .iter()
        .map(|(name, path)| (path.as_str(), name.as_str()))
        .collect();
    let mut around = Around::default();
    for file in picked.iter_mut() {
        let path = text(&file.path);
        let Some(&name) = names.get(path.as_str()) else {
            continue;
        };
        // With duplicate names the full path is used, so it does not become a directory in the
        // workspace.
        if name == path.trim_start_matches('/') {
            continue;
        }
        if file.direct {
            if matches!(clean(name), Ok(Some(_))) {
                name.clone_into(&mut file.name);
            }
        } else if name == file.name && name.contains('/') {
            around.from_top = true;
        }
    }
    let here: HashSet<String> = picked.iter().map(|file| text(&file.path)).collect();
    for (name, path) in &used {
        // A name leading outside the copied directory is reported missing rather than written
        // elsewhere.
        if here.contains(path) || !matches!(clean(name), Ok(Some(_))) {
            continue;
        }
        let content = bounded(&PathBuf::from(path), name)?;
        around.files.push((name.clone(), content));
        around.from_top = true;
    }
    Ok(around)
}
