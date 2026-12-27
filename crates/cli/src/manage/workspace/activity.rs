//! Ai đã đổi gì, khi nào: từ những bản app giữ trên máy và từ Git.

mod show;

use std::collections::HashMap;

use anyhow::Result;
use s1post_git::Git;
use s1post_local::ChangeKind;
use s1post_store::{Kind, Workspace, kind_of};

pub use show::run;

use crate::{
    args::ElementKind,
    manage::{find, space::Space},
};

pub struct Change {
    /// Mili giây từ 1970.
    at: i64,
    /// `None` là thay đổi trên máy này mà chưa commit.
    author: Option<String>,
    title: Option<String>,
    items: Vec<Item>,
}

struct Item {
    name: String,
    action: &'static str,
    /// Tên loại như trong JSON của phần tử; trống khi không đoán được.
    kind: String,
}

/// Người dùng muốn xem gì.
pub struct Wanted {
    pub limit: usize,
    pub contributor: Option<String>,
    pub kinds: Vec<ElementKind>,
    pub markdown: bool,
    pub brief: bool,
}

/// Mới nhất đứng đầu.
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

/// Không hỏi được Git thì vẫn còn lịch sử trên máy.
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
                // Phần tử đã bị xóa thì chỉ còn đường dẫn để đoán loại.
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
