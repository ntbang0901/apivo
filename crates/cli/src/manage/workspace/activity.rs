//! Who changed what, and when: from the versions the app keeps on this machine and from Git.

mod show;

use std::collections::HashMap;

use anyhow::Result;
use apivo_git::Git;
use apivo_local::ChangeKind;
use apivo_store::{Kind, Workspace, kind_of};

pub use show::run;

use crate::{
    args::ElementKind,
    manage::{find, space::Space},
};

pub struct Change {
    /// Milliseconds since 1970.
    at: i64,
    /// `None` is a change on this machine that is not committed yet.
    author: Option<String>,
    title: Option<String>,
    items: Vec<Item>,
}

struct Item {
    name: String,
    action: &'static str,
    /// Kind name as in an item's JSON; empty when it cannot be told.
    kind: String,
}

/// What the user wants to see.
pub struct Wanted {
    pub limit: usize,
    pub contributor: Option<String>,
    pub kinds: Vec<ElementKind>,
    pub markdown: bool,
    pub brief: bool,
}

/// Newest first.
pub fn recent(space: &Space, limit: usize) -> Result<Vec<Change>> {
    let mut all = local(space, limit)?;
    all.extend(commits(&space.files, limit));
    all.sort_by_key(|change| std::cmp::Reverse(change.at));
    all.truncate(limit);
    Ok(all)
}

fn local(space: &Space, limit: usize) -> Result<Vec<Change>> {
    let Some(db) = space.db()? else {
        return Ok(vec![]);
    };
    let rows = db.changes(space.local_id(db)?)?;
    let changes = rows.into_iter().rev().filter_map(|row| {
        let action = match row.action {
            ChangeKind::Baseline => return None,
            ChangeKind::Created => "created",
            ChangeKind::Edited => "edited",
            ChangeKind::Moved => "moved",
            ChangeKind::Removed => "removed",
            ChangeKind::Restored => "restored",
            ChangeKind::Imported => "imported",
            ChangeKind::Synced => "synced",
            ChangeKind::Agent => "changed by an agent",
        };
        Some(Change {
            at: row.at,
            author: None,
            title: None,
            items: vec![Item {
                name: row.name,
                action,
                kind: row.kind,
            }],
        })
    });
    Ok(changes.take(limit).collect())
}

/// Without Git there is still the local history.
fn commits(files: &Workspace, limit: usize) -> Vec<Change> {
    let root = files.root();
    if Git::repo_of(root).is_none() {
        return vec![];
    }
    let git = Git::new(root);
    let Ok(prefix) = git.prefix() else {
        return vec![];
    };
    let own: Vec<String> = Workspace::own_paths(root)
        .iter()
        .map(|path| find::relative(files, path))
        .collect();
    let own: Vec<&str> = own.iter().map(String::as_str).collect();
    let Ok(log) = git.log(&own, limit, false) else {
        return vec![];
    };
    let names: HashMap<String, (String, Kind)> = files
        .entries()
        .map(|entry| {
            let path = find::relative(files, &entry.path);
            (path, (find::address(files, &entry.id), entry.kind))
        })
        .collect();
    log.into_iter()
        .map(|commit| {
            let items = commit.files.iter().filter_map(|file| {
                let path = file.path.strip_prefix(&prefix)?;
                let action = match file.status {
                    'A' => "created",
                    'D' => "removed",
                    'R' => "moved",
                    _ => "edited",
                };
                let known = names.get(path);
                let name = known.map_or_else(|| path.to_owned(), |(name, _)| name.clone());
                // A deleted item only has its path left to tell the kind from.
                let kind = known.map(|(_, kind)| *kind).or_else(|| kind_of(path));
                let kind = kind.and_then(|kind| serde_json::to_value(kind).ok());
                Some(Item {
                    name,
                    action,
                    kind: kind
                        .and_then(|kind| kind.as_str().map(str::to_owned))
                        .unwrap_or_default(),
                })
            });
            Change {
                at: commit.at,
                items: items.collect(),
                author: Some(commit.author),
                title: Some(commit.title),
            }
        })
        .collect()
}
