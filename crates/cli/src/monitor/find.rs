//! Turns what the user types for `--collection`, `-e` and `-i` into IDs in the workspace.

use anyhow::{Result, bail};
use s1post_store::{Doc, Entry, Workspace};

use crate::text::clean;

/// Names of the folders from the collection down to the item, then its own name.
fn path_of(files: &Workspace, id: &str) -> Vec<String> {
    let line = files.lineage(id).into_iter().rev();
    line.map(|entry| entry.doc.name().to_owned()).collect()
}

fn only(files: &Workspace, found: Vec<&Entry>, what: &str, typed: &str) -> Result<String> {
    match found[..] {
        [one] => Ok(one.id.clone()),
        [] => bail!("the workspace has no {what} \"{}\"", clean(typed)),
        _ => {
            let places: Vec<String> = found
                .iter()
                .map(|entry| format!("{} ({})", path_of(files, &entry.id).join("/"), entry.id))
                .collect();
            bail!(
                "more than one {what} matches \"{}\": {}. Give an ID or the full path",
                clean(typed),
                clean(&places.join(", "))
            )
        }
    }
}

pub fn collection(files: &Workspace, typed: &str) -> Result<String> {
    let all = files
        .collections()
        .iter()
        .filter_map(|id| files.get(id).ok());
    let found = all
        .filter(|entry| entry.id == typed || entry.doc.name() == typed)
        .collect();
    only(files, found, "collection", typed)
}

pub fn environment(files: &Workspace, typed: &str) -> Result<String> {
    let all = files
        .environments()
        .iter()
        .filter_map(|id| files.get(id).ok());
    let found = all
        .filter(|entry| entry.id == typed || entry.doc.name() == typed)
        .collect();
    only(files, found, "environment", typed)
}

/// A folder or request, by ID, name or "Folder/Request" path.
pub fn item(files: &Workspace, within: Option<&str>, typed: &str) -> Result<String> {
    let inside =
        |id: &str| within.is_none_or(|top| files.lineage(id).iter().any(|entry| entry.id == top));
    let found = files
        .entries()
        .filter(|entry| matches!(entry.doc.as_ref(), Doc::Folder(_) | Doc::Request(_)))
        .filter(|entry| inside(&entry.id))
        .filter(|entry| {
            let path = path_of(files, &entry.id);
            entry.id == typed
                || entry.doc.name() == typed
                || path.join("/") == typed
                || path.get(1..).is_some_and(|rest| rest.join("/") == typed)
        });
    let mut found: Vec<&Entry> = found.collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    only(files, found, "folder or request", typed)
}

/// IDs of the requests inside these items, in the order given.
pub fn requests_in(files: &Workspace, items: &[String]) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    let mut waiting: Vec<String> = items.iter().rev().cloned().collect();
    while let Some(id) = waiting.pop() {
        let Ok(entry) = files.get(&id) else { continue };
        if matches!(entry.doc.as_ref(), Doc::Request(_)) && !found.contains(&id) {
            found.push(id);
        }
        waiting.extend(entry.children.iter().rev().cloned());
    }
    found
}
