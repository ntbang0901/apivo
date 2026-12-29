//! Monitors and gRPC definition files as synced items. They are not in the tree, so they stand at
//! the outermost level with a kind of their own.

use std::{collections::HashSet, fs, path::Path, time::SystemTime};

use apivo_store::{Content, StoreError, Workspace};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;

use crate::{Node, Snapshot, state::Reason};

/// Something outside the tree that is on this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beside {
    Monitor,
    /// Path from the workspace root.
    File(String),
}

impl Beside {
    /// Content currently on disk.
    pub(crate) fn content(&self, ws: &Workspace, id: &str) -> Option<Content> {
        match self {
            Self::Monitor => ws.raw_monitor(id).ok().flatten(),
            Self::File(path) => read_file(path, &ws.shared_file(path).ok()?),
        }
    }

    /// Removes it from the workspace, keeping a copy in `trash`.
    pub(crate) fn discard(
        &self,
        ws: &mut Workspace,
        id: &str,
        trash: &Path,
    ) -> Result<(), StoreError> {
        let folder = trash.join(apivo_store::new_id());
        let keep = |name: &str, bytes: &[u8]| {
            let path = folder.join(name);
            fs::create_dir_all(&folder)
                .and_then(|()| fs::write(&path, bytes))
                .map_err(|source| StoreError::Io { path, source })
        };
        match self {
            Self::Monitor => {
                let (text, _) = ws.take_monitor(id)?;
                keep("monitor.yaml", text.as_bytes())
            }
            Self::File(path) => {
                let on_disk = ws.shared_file(path)?;
                let bytes = fs::read(&on_disk).map_err(|source| StoreError::Io {
                    path: on_disk,
                    source,
                })?;
                keep(path.rsplit('/').next().unwrap_or(path), &bytes)?;
                ws.remove_shared(path)
            }
        }
    }
}

/// Kind of the item that holds a definition file. `name` is a path from the workspace root.
pub const FILE: &str = "file";
/// Anything larger than this is not read into memory.
const MOST_BYTES: u64 = 16 << 20;
/// Stands in for the content of an oversized file: it records the size, and the item carrying it is
/// never sent.
pub(crate) const TOO_LARGE: &str = "tooLarge";

/// The same path gives the same ID on every machine. Case is ignored, because macOS and Windows
/// disks treat those as one file.
pub fn file_id(path: &str) -> String {
    let name = path.to_lowercase();
    let id = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, name.as_bytes());
    format!("file-{}", id.simple())
}

pub(crate) fn file_path(content: &Content) -> Option<&str> {
    content.get("name").and_then(Value::as_str)
}

/// Text files travel as text so that edits to different lines on both sides can be merged; the rest
/// travel as bytes.
pub(crate) fn file_content(path: &str, bytes: &[u8]) -> Content {
    let is_text = path == apivo_store::SHARED_FILE
        || path == apivo_store::EARLIER_SHARED_FILE
        || [
            ".proto", ".csv", ".tsv", ".json", ".jsonl", ".ndjson", ".js", ".txt", ".sql",
        ]
        .iter()
        .any(|end| path.ends_with(end));
    let text = std::str::from_utf8(bytes).ok().filter(|_| is_text);
    let (key, value) = match text {
        Some(text) => ("text", text.to_owned()),
        None => ("data", STANDARD.encode(bytes)),
    };
    Content::from_iter([
        ("kind".to_owned(), FILE.into()),
        ("name".to_owned(), path.into()),
        (key.to_owned(), value.into()),
    ])
}

pub(crate) fn file_bytes(content: &Content) -> Option<Vec<u8>> {
    let field = |key: &str| content.get(key).and_then(Value::as_str);
    match field("text") {
        Some(text) => Some(text.as_bytes().to_vec()),
        None => STANDARD.decode(field("data")?).ok(),
    }
}

/// Reads the file at `path`. `None` means it cannot be read.
pub(crate) fn read_file(path: &str, on_disk: &Path) -> Option<Content> {
    let size = fs::metadata(on_disk).ok()?.len();
    if size > MOST_BYTES {
        return Some(Content::from_iter([
            ("kind".to_owned(), FILE.into()),
            ("name".to_owned(), path.into()),
            (TOO_LARGE.to_owned(), size.into()),
        ]));
    }
    Some(file_content(path, &fs::read(on_disk).ok()?))
}

pub(crate) fn stamp(on_disk: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(on_disk).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Common disks take no longer name for one file or folder.
const LONGEST_NAME: usize = 255;

/// The server delivered a file item this machine cannot write: an unsafe path, an ID that does not
/// match the path, or missing content.
pub(crate) fn misfit_file(id: &str, node: &Node) -> Option<Reason> {
    let fits = file_path(&node.content).is_some_and(|path| {
        apivo_store::is_shared_path(path)
            && file_id(path) == id
            && path.split('/').all(|part| part.len() <= LONGEST_NAME)
    });
    (!fits || file_bytes(&node.content).is_none()).then_some(Reason::NotTaken)
}

fn is_shared(content: &Content) -> bool {
    content.get("kind").and_then(Value::as_str) == Some(FILE)
}

/// What is on disk now leaves no room for this shared file.
pub(crate) fn is_blocked(ws: &Workspace, content: &Content) -> bool {
    is_shared(content) && file_path(content).is_some_and(|path| !ws.has_room_for_shared(path))
}

/// The item, or a file it carries, sits behind a symlink of the user's own. `at` is where the item
/// was last seen, from the workspace root.
pub(crate) fn is_behind_link(ws: &Workspace, content: &Content, at: Option<&Path>) -> bool {
    if is_shared(content) {
        return file_path(content).is_some_and(|path| ws.is_behind_link(Path::new(path)));
    }
    let Some(at) = at else {
        return false;
    };
    let carried = content.get("files").and_then(Value::as_object);
    let home = at.parent().unwrap_or(at);
    ws.is_behind_link(at)
        || carried.is_some_and(|files| files.keys().any(|name| ws.is_behind_link(&home.join(name))))
}

fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(at, _)| &path[..at])
}

/// Every folder the files of `tree` sit in, as the ID a file with that path would have.
pub(crate) fn file_folders(tree: &Snapshot) -> HashSet<String> {
    (tree.values().filter(|node| node.kind == FILE))
        .filter_map(|node| file_path(&node.content))
        .flat_map(folders_of)
        .map(file_id)
        .collect()
}

/// This file would also have to be a folder, or one of its folders is a file.
pub(crate) fn is_file_and_folder(
    id: &str,
    node: &Node,
    tree: &Snapshot,
    folders: &HashSet<String>,
) -> bool {
    let mut above = file_path(&node.content).into_iter().flat_map(folders_of);
    folders.contains(id) || above.any(|folder| tree.contains_key(&file_id(folder)))
}
