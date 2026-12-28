//! Definition files travel with requests, folders and collections to another workspace, templates
//! included. Code shared by mocks goes the same way.
//!
//! Paths in definitions are relative to the workspace root, so without copying they would point at
//! nothing on the other side.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Component, Path, PathBuf},
    sync::Mutex,
};

use s1post_grpc::Schema;
use s1post_store::{Doc, GrpcDefinition, Tree};

use super::{
    disk::{Disk, expand},
    source::{is_link, is_set},
};
use crate::ApiError;

#[derive(Default)]
pub(crate) struct Carried {
    /// The file was written at the destination.
    pub files: Vec<String>,
    /// A file in the same place with other content exists there and was kept.
    pub kept: Vec<String>,
}

/// Every definition set in these items and inside them.
pub(crate) fn definitions_of(trees: &[Tree]) -> Vec<GrpcDefinition> {
    let mut found = vec![];
    let mut queue: Vec<&Tree> = trees.iter().collect();
    while let Some(tree) = queue.pop() {
        queue.extend(&tree.children);
        found.extend(definition_of(&tree.doc).cloned());
    }
    found
}

/// The definition set on this item itself.
pub(crate) fn definition_of(doc: &Doc) -> Option<&GrpcDefinition> {
    match doc {
        Doc::Grpc(doc) => doc.definition.as_ref(),
        Doc::Collection(doc) => doc.grpc.definition.as_ref(),
        Doc::Folder(doc) => doc.grpc.definition.as_ref(),
        _ => None,
    }
}

/// Code shared by mocks.
const SHARED_CODE: &str = "mocks/_lib/";

fn is_inside(path: &str) -> bool {
    Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

/// Only definition files inside the workspace: someone else's collection must not pull any other
/// file.
fn is_definition(path: &str) -> bool {
    is_inside(path) && (path.ends_with(".proto") || is_set(path))
}

fn is_carried(path: &str) -> bool {
    is_definition(path) || (is_inside(path) && path.starts_with(SHARED_CODE))
}

/// The files these definitions need, imported ones included.
fn needed(root: &Path, definitions: &[GrpcDefinition]) -> BTreeSet<String> {
    let disk = Disk {
        root: root.to_owned(),
        seen: Mutex::default(),
    };
    let mut found = BTreeSet::new();
    for definition in definitions {
        let chosen: Vec<String> = definition
            .files
            .iter()
            .filter(|file| !is_link(file) && !Path::new(file).is_absolute())
            .cloned()
            .collect();
        let files = expand(&disk, &chosen, &mut vec![]);
        let (sets, protos): (Vec<String>, Vec<String>) =
            files.into_iter().partition(|file| is_set(file));
        let used = Schema::files_used(&disk, &protos, &definition.import_paths);
        found.extend(used.into_iter().map(|(_, path)| path));
        // A file with syntax errors still travels, so it can be fixed there.
        found.extend(protos);
        found.extend(sets);
    }
    found.retain(|path| is_definition(path));
    found
}

/// Content of the files these definitions need. Unreadable files are skipped.
pub(crate) fn pack(root: &Path, definitions: &[GrpcDefinition]) -> Vec<(String, Vec<u8>)> {
    let read = |path: String| Some((fs::read(root.join(&path)).ok()?, path));
    needed(root, definitions)
        .into_iter()
        .filter_map(read)
        .map(|(content, path)| (path, content))
        .collect()
}

/// Writes into workspace `to` the definition files it lacks. The list may come from a hand-edited
/// template, so paths are checked again here.
pub(crate) fn unpack(to: &Path, mut files: Vec<(String, Vec<u8>)>) -> Result<Carried, ApiError> {
    files.retain(|(path, _)| is_definition(path));
    write_missing(to, files)
}

/// A failure midway leaves no file behind.
fn write_missing(to: &Path, files: Vec<(String, Vec<u8>)>) -> Result<Carried, ApiError> {
    let mut carried = Carried::default();
    // Someone else's repository may make `_lib` a symlink out of the workspace.
    let is_led_away = fs::symlink_metadata(to.join(SHARED_CODE.trim_end_matches('/')))
        .is_ok_and(|meta| meta.is_symlink());
    for (path, content) in files.into_iter().filter(|(path, _)| is_carried(path)) {
        let target = to.join(&path);
        if is_led_away && path.starts_with(SHARED_CODE) {
            carried.kept.push(path);
            continue;
        }
        let failed = match fs::read(&target) {
            Ok(old) if old == content => continue,
            Ok(_) => {
                carried.kept.push(path);
                continue;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let written = target
                    .parent()
                    .map_or(Ok(()), fs::create_dir_all)
                    .and_then(|()| fs::write(&target, content));
                match written {
                    Ok(()) => {
                        carried.files.push(path);
                        continue;
                    }
                    Err(error) => {
                        format!("could not write {path} in the receiving workspace: {error}")
                    }
                }
            }
            Err(error) => format!("could not read {path} in the receiving workspace: {error}"),
        };
        discard(to, &carried.files);
        return Err(ApiError::refused(failed));
    }
    Ok(carried)
}

/// Deletes the files just written, and emptied directories.
pub(crate) fn discard(to: &Path, files: &[String]) {
    for path in files.iter().filter(|path| is_carried(path)) {
        let target = to.join(path);
        if fs::remove_file(&target).is_err() {
            continue;
        }
        let folders = target.ancestors().skip(1);
        for folder in folders.take_while(|folder| *folder != to) {
            if fs::remove_dir(folder).is_err() {
                break;
            }
        }
    }
}

/// Removes copied files, except those edited at the destination.
fn remove(from: &Path, to: &Path, files: &[String]) {
    let is_same = |path: &&String| {
        matches!(
            (fs::read(from.join(path)), fs::read(to.join(path))),
            (Ok(source), Ok(copied)) if source == copied
        )
    };
    let untouched: Vec<String> = files.iter().filter(is_same).cloned().collect();
    discard(to, &untouched);
}

pub(crate) async fn carry(
    from: PathBuf,
    to: PathBuf,
    definitions: Vec<GrpcDefinition>,
    shared: Vec<(String, Vec<u8>)>,
) -> Result<Carried, ApiError> {
    let work = move || {
        let mut files = pack(&from, &definitions);
        files.extend(shared);
        write_missing(&to, files)
    };
    tokio::task::spawn_blocking(work).await?
}

pub(crate) async fn take_back(
    from: PathBuf,
    to: PathBuf,
    files: Vec<String>,
) -> Result<(), ApiError> {
    tokio::task::spawn_blocking(move || remove(&from, &to, &files)).await?;
    Ok(())
}
