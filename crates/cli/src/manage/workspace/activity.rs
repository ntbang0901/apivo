//! Ai đã đổi gì, khi nào: từ những bản app giữ trên máy và từ Git.

use std::collections::HashMap;

use anyhow::Result;
use s1post_git::Git;
use s1post_local::ChangeKind;
use s1post_store::Workspace;
use serde_json::{Value, json};
use time::{
    OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339, macros::format_description,
};

use crate::manage::{
    find,
    out::{Out, table},
    space::Space,
};

pub struct Change {
    /// Mili giây từ 1970.
    at: i64,
    /// `None` là thay đổi trên máy này mà chưa commit.
    author: Option<String>,
    title: Option<String>,
    items: Vec<(String, &'static str)>,
}

impl Change {
    pub fn view(&self) -> Value {
        let at = OffsetDateTime::from_unix_timestamp(self.at / 1000).ok();
        json!({
            "at": at.and_then(|at| at.format(&Rfc3339).ok()),
            "author": self.author,
            "title": self.title,
            "items": self
                .items
                .iter()
                .map(|(name, action)| json!({"name": name, "action": action}))
                .collect::<Vec<_>>(),
        })
    }

    pub fn row(&self, offset: UtcOffset) -> Vec<String> {
        let format = format_description!("[year]-[month]-[day] [hour]:[minute]");
        let at = OffsetDateTime::from_unix_timestamp(self.at / 1000).ok();
        let at = at.and_then(|at| at.to_offset(offset).format(format).ok());
        let items = self.items.iter().map(|(name, action)| {
            let verb = match *action {
                "created" => "thêm",
                "removed" => "xóa",
                "moved" => "chuyển",
                "restored" => "khôi phục",
                "imported" => "nhập",
                _ => "sửa",
            };
            format!("{verb} {name}")
        });
        let mut items: Vec<String> = items.collect();
        if items.len() > 3 {
            let more = items.len() - 3;
            items.truncate(3);
            items.push(format!("và {more} mục nữa"));
        }
        vec![
            at.unwrap_or_default(),
            self.author.clone().unwrap_or_else(|| "máy này".to_owned()),
            self.title.clone().unwrap_or_default(),
            items.join(", "),
        ]
    }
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
        };
        Some(Change {
            at: row.at,
            author: None,
            title: None,
            items: vec![(row.name, action)],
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
    let names: HashMap<String, String> = files
        .entries()
        .map(|entry| {
            let path = find::relative(files, &entry.path);
            (path, find::address(files, &entry.id))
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
                let name = names.get(path).cloned().unwrap_or_else(|| path.to_owned());
                Some((name, action))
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

pub fn run(
    space: &Space,
    limit: usize,
    contributor: Option<&str>,
    out: &Out,
    offset: UtcOffset,
) -> Result<()> {
    let mut all = recent(
        space,
        if contributor.is_some() {
            usize::MAX
        } else {
            limit
        },
    )?;
    if let Some(wanted) = contributor.map(find::folded) {
        all.retain(|change| {
            let author = change.author.as_deref();
            author.is_some_and(|author| find::folded(author).contains(&wanted))
        });
        all.truncate(limit);
    }
    let json: Vec<Value> = all.iter().map(Change::view).collect();
    out.emit(&Value::from(json), || {
        if all.is_empty() {
            return "Chưa có thay đổi nào được ghi lại".to_owned();
        }
        table(
            &all.iter()
                .map(|change| change.row(offset))
                .collect::<Vec<_>>(),
        )
    })
}
