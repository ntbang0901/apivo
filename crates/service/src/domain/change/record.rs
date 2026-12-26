//! Ghi lại mỗi lần một phần tử đổi, dù app ghi hay file bị sửa từ bên ngoài.

use std::{collections::HashMap, sync::Arc};

use s1post_local::{ChangeKind, ItemVersion, now};
use s1post_store::{Change, Doc, Entry, Kind, Workspace, file_text};

use crate::{ApiError, App};

/// Bản gần nhất app đã thấy của từng phần tử, để có được bản trước khi nó đổi.
#[derive(Default)]
pub(crate) struct Shadow(HashMap<String, Seen>);

#[derive(Clone)]
struct Seen {
    kind: Kind,
    name: String,
    parent: Option<String>,
    order: i64,
    written: Arc<Doc>,
}

impl Seen {
    fn of(entry: &Entry) -> Self {
        Self {
            kind: entry.kind,
            name: entry.doc.name().to_owned(),
            parent: entry.parent.clone(),
            order: entry.order,
            written: entry.written().clone(),
        }
    }

    fn version(&self, id: &str, action: ChangeKind) -> Option<ItemVersion> {
        let kind = serde_json::to_value(self.kind).ok()?;
        Some(ItemVersion {
            item: id.to_owned(),
            kind: kind.as_str()?.to_owned(),
            name: self.name.clone(),
            parent: self.parent.clone(),
            action,
            // File chưa từng ghi thứ tự thì đứng cuối; khi đưa về nó vẫn đứng cuối.
            text: file_text(id, self.order.min(1 << 52), &self.written).ok()?,
        })
    }
}

impl Shadow {
    pub fn of(files: &Workspace) -> Self {
        let readable = files.entries().filter(|entry| entry.problem.is_none());
        Self(
            readable
                .map(|entry| (entry.id.clone(), Seen::of(entry)))
                .collect(),
        )
    }

    /// Các bản cần ghi cho những gì vừa đổi. `reason` là việc người dùng đang làm, khi nó không chỉ
    /// là sửa.
    pub fn follow(
        &mut self,
        files: &Workspace,
        change: &Change,
        reason: Option<ChangeKind>,
    ) -> Vec<ItemVersion> {
        let mut found = vec![];
        let mut ids: Vec<&String> = change.added.iter().chain(&change.changed).collect();
        if change.moved {
            // Chuyển chỗ mà nội dung không đổi thì không nằm trong hai danh sách kia.
            let strayed = self
                .0
                .iter()
                .filter(|(id, seen)| files.get(id).is_ok_and(|entry| entry.parent != seen.parent));
            let strayed: Vec<String> = strayed.map(|(id, _)| id.clone()).collect();
            ids.extend(
                files
                    .entries()
                    .map(|entry| &entry.id)
                    .filter(|id| strayed.contains(id)),
            );
        }
        ids.sort();
        ids.dedup();
        for id in ids {
            let Ok(entry) = files.get(id) else { continue };
            // File đang hỏng dở: giữ bản đọc được cuối cùng để so khi nó lành lại.
            if entry.problem.is_some() {
                continue;
            }
            let next = Seen::of(entry);
            let action = match self.0.get(id) {
                None => reason.unwrap_or(ChangeKind::Created),
                Some(old) => {
                    let moved = old.parent != next.parent;
                    if old.written == next.written && !moved {
                        // Chỉ đổi thứ tự trong danh sách thì không đáng một dòng lịch sử. Giữ bản cũ
                        // để lần sửa sau vẫn nhận ra nó đã nằm trong lịch sử.
                        continue;
                    }
                    found.extend(old.version(id, ChangeKind::Baseline));
                    let edited = if moved {
                        ChangeKind::Moved
                    } else {
                        ChangeKind::Edited
                    };
                    reason.unwrap_or(edited)
                }
            };
            found.extend(next.version(id, action));
            self.0.insert(id.clone(), next);
        }
        for id in &change.removed {
            if let Some(seen) = self.0.remove(id) {
                found.extend(seen.version(id, ChangeKind::Baseline));
                found.extend(seen.version(id, ChangeKind::Removed));
            }
        }
        found
    }
}

/// Ghi các bản vào cơ sở dữ liệu. Không ghi được thì việc người dùng đang làm vẫn xong, chỉ mất lịch sử.
pub(crate) fn save(app: &App, workspace: &str, versions: &[ItemVersion]) {
    if versions.is_empty() {
        return;
    }
    let keep = app.settings().changes.keep;
    if let Err(error) = app.db().record_changes(workspace, versions, now(), keep) {
        let why = crate::diary::scrub(&error.to_string());
        app.diary()
            .note(&format!("không ghi được lịch sử thay đổi: {why}"));
    }
}

/// Bỏ những bản đã quá số ngày giữ.
pub(crate) fn prune(app: &App, workspace: &str) -> Result<(), ApiError> {
    let days = app.settings().changes.days;
    if days > 0 {
        let before = now() - i64::from(days) * 24 * 60 * 60 * 1000;
        app.db().prune_changes(workspace, before)?;
    }
    Ok(())
}
