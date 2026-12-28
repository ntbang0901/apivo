//! Addresses an item by file path, name path such as "Shop/Orders/Get", or ID.

use std::path::Path;

use anyhow::Result;
use icu_normalizer::ComposingNormalizerBorrowed;
use s1post_shared::workspace::real;
use s1post_store::{Entry, GLOBALS, Kind, Workspace};
use serde_json::{Value, json};

use crate::fail::{Code, Fail};

/// How many same-named items an error lists. `--json` always has them all.
const LISTED: usize = 10;

/// Text for comparing names: the same accented letter can be composed in two ways.
pub fn normal(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(text.trim())
        .into_owned()
}

pub fn folded(text: &str) -> String {
    normal(text).to_lowercase()
}

/// Names of the levels from the collection down to the item.
pub fn trail(files: &Workspace, id: &str) -> Vec<String> {
    let line = files.lineage(id);
    line.iter()
        .rev()
        .map(|entry| entry.doc.name().to_owned())
        .collect()
}

/// The name path of an item, which every command accepts back.
pub fn address(files: &Workspace, id: &str) -> String {
    trail(files, id).join("/")
}

/// File path relative to the workspace root, always with `/`.
pub fn relative(files: &Workspace, path: &Path) -> String {
    relative_of(path.strip_prefix(files.root()).unwrap_or(path))
}

pub fn relative_of(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

/// An item of one of the given kinds. `what` names the kind in errors.
pub fn item<'a>(files: &'a Workspace, key: &str, kinds: &[Kind], what: &str) -> Result<&'a Entry> {
    let mut found = lookup(files, key, kinds);
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(missing(files, key, kinds, what).into()),
        _ => Err(ambiguous(files, key, what, &found).into()),
    }
}

/// Every item matching the typed text. File paths and IDs win over names.
pub fn lookup<'a>(files: &'a Workspace, key: &str, kinds: &[Kind]) -> Vec<&'a Entry> {
    let fits = |entry: &&Entry| kinds.contains(&entry.kind) && entry.id != GLOBALS;
    if let Some(entry) = by_path(files, key).filter(fits) {
        return vec![entry];
    }
    if let Some(entry) = files.get(key).ok().filter(fits) {
        return vec![entry];
    }
    let wanted = normal(key);
    let wanted = wanted.trim_matches('/');
    let ends = format!("/{wanted}");
    let mut full = vec![];
    let mut tail = vec![];
    for entry in files.entries().filter(fits) {
        let name = normal(&address(files, &entry.id));
        if name == wanted {
            full.push(entry);
        } else if name.ends_with(&ends) {
            tail.push(entry);
        }
    }
    let mut found = if full.is_empty() { tail } else { full };
    found.sort_by(|one, two| one.path.cmp(&two.path));
    found
}

/// The file of an item, or the folder of a collection or folder.
fn by_path<'a>(files: &'a Workspace, key: &str) -> Option<&'a Entry> {
    let typed = Path::new(key);
    let place = [typed.to_owned(), files.root().join(typed)]
        .into_iter()
        .find(|path| path.exists())?;
    let place = real(&place);
    files.entries().find(|entry| {
        let path = real(&entry.path);
        path == place || (entry.kind.has_directory() && path.parent() == Some(place.as_path()))
    })
}

pub fn view(files: &Workspace, entry: &Entry) -> Value {
    json!({
        "id": entry.id,
        "kind": entry.kind,
        "name": entry.doc.name(),
        "path": address(files, &entry.id),
        "file": relative(files, &entry.path),
    })
}

fn ambiguous(files: &Workspace, key: &str, what: &str, found: &[&Entry]) -> Fail {
    let mut lines: Vec<_> = found
        .iter()
        .take(LISTED)
        .map(|entry| {
            let file = relative(files, &entry.path);
            format!("  {}  ({file}, ID {})", address(files, &entry.id), entry.id)
        })
        .collect();
    if found.len() > LISTED {
        lines.push(format!("  … and {} more", found.len() - LISTED));
    }
    let mut fail = Fail::new(
        Code::Ambiguous,
        format!(
            "{} matches for {what} \"{key}\"; use the file path or ID:\n{}",
            found.len(),
            lines.join("\n")
        ),
    );
    fail.matches = found.iter().map(|entry| view(files, entry)).collect();
    fail
}

fn missing(files: &Workspace, key: &str, kinds: &[Kind], what: &str) -> Fail {
    let wanted = folded(key.rsplit('/').next().unwrap_or(key));
    let mut near: Vec<String> = files
        .entries()
        .filter(|entry| kinds.contains(&entry.kind) && entry.id != GLOBALS)
        .filter(|entry| {
            let name = folded(entry.doc.name());
            !wanted.is_empty() && (name.contains(&wanted) || wanted.contains(&name))
        })
        .map(|entry| address(files, &entry.id))
        .collect();
    near.sort();
    near.truncate(5);
    let mut message = format!("no {what} matches \"{key}\"");
    if !near.is_empty() {
        message += &format!(", did you mean: {}?", near.join(", "));
    }
    Fail::not_found(message)
}
