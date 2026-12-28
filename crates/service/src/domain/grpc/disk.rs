//! Reads definitions from local files and compiles them.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

use s1post_grpc::{Problem, Schema, Sources};
use s1post_store::GrpcDefinition;

use super::source::{Loaded, MOST_FILES, is_link, is_set};
use crate::space::lock;

/// What was read, with modification time and size at read.
pub(super) type Stamps = Vec<(PathBuf, Option<(SystemTime, u64)>)>;
/// Reads definition files and remembers their state.
pub(super) struct Disk {
    pub(super) root: PathBuf,
    pub(super) seen: Mutex<Stamps>,
}

impl Disk {
    fn path(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    fn watch(&self, path: &Path) {
        let stamp = fs::metadata(path)
            .ok()
            .and_then(|found| Some((found.modified().ok()?, found.len())));
        lock(&self.seen).push((path.to_owned(), stamp));
    }
}

impl Sources for Disk {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        // Definitions may come from someone else's collection, so no other file type is read.
        if !path.ends_with(".proto") && !is_set(path) {
            return None;
        }
        let path = self.path(path);
        self.watch(&path);
        fs::read(path).ok()
    }
}

pub(super) fn unchanged(stamps: &Stamps) -> bool {
    stamps.iter().all(|(path, stamp)| {
        let now = fs::metadata(path)
            .ok()
            .and_then(|found| Some((found.modified().ok()?, found.len())));
        now == *stamp
    })
}

/// A chosen directory often holds a whole project; the `.proto` files of tools and libraries there
/// are not the user's definitions.
pub(super) fn is_ignored(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// Expands directories into the `.proto` files inside.
pub(super) fn expand(disk: &Disk, files: &[String], problems: &mut Vec<Problem>) -> Vec<String> {
    let mut found = vec![];
    for file in files.iter().filter(|file| !is_link(file)) {
        let file = file.trim_end_matches('/');
        if !disk.path(file).is_dir() {
            found.push(file.to_owned());
            continue;
        }
        let mut folders = vec![file.to_owned()];
        while let Some(folder) = folders.pop() {
            let path = disk.path(&folder);
            disk.watch(&path);
            let entries = fs::read_dir(path).into_iter().flatten().flatten();
            for entry in entries {
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if is_ignored(&name) {
                    continue;
                }
                let child = format!("{folder}/{name}");
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(child);
                } else if name.ends_with(".proto") {
                    found.push(child);
                }
            }
            if found.len() + folders.len() > MOST_FILES {
                problems.push(Problem::about(
                    file,
                    format!(
                        "the directory has more than {MOST_FILES} entries; choose a narrower one"
                    ),
                ));
                return found;
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Merges `FileDescriptorSet`s: concatenating bytes merges the file lists.
pub(super) fn compile(disk: &Disk, definition: &GrpcDefinition, linked: &[u8]) -> Loaded {
    let mut problems = vec![];
    let files = expand(disk, &definition.files, &mut problems);
    let (sets, protos): (Vec<String>, Vec<String>) =
        files.iter().cloned().partition(|file| is_set(file));
    let mut schema = if protos.is_empty() {
        None
    } else {
        match Schema::compile(disk, &protos, &definition.import_paths) {
            Ok(schema) => Some(schema),
            Err(found) => {
                problems.extend(found);
                None
            }
        }
    };
    if !sets.is_empty() || !linked.is_empty() {
        let mut all = schema.as_ref().map(Schema::to_set).unwrap_or_default();
        all.extend_from_slice(linked);
        for set in &sets {
            match disk.read(set) {
                Some(data) => all.extend(data),
                None => problems.push(Problem::about(set, "could not read this file")),
            }
        }
        match Schema::from_set(&all) {
            Ok(joined) => schema = Some(joined),
            Err(found) => problems.extend(found),
        }
    }
    if let Some(schema) = &schema {
        problems.extend(schema.unusable().iter().cloned());
    }
    Loaded {
        schema: schema.map(Arc::new),
        problems,
        files,
    }
}
