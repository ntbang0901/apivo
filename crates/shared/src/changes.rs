//! Which versions each item turns into in the on-machine history, the same whether the app or the
//! command line writes them.

use std::{collections::HashMap, sync::Arc};

use apivo_local::{ChangeKind, ItemVersion};
use apivo_store::{Change, Doc, Entry, Kind, Workspace, file_text};

/// The last seen version of each item, so there is a previous version when it changes.
#[derive(Default)]
pub struct Shadow(HashMap<String, Seen>);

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
            // A file that never recorded an order sorts last, and it still sorts last when put
            // back.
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

    /// The content before what just changed.
    pub fn last(&self, id: &str) -> Option<&Doc> {
        self.0.get(id).map(|seen| seen.written.as_ref())
    }

    /// The versions to record for what just changed. `reason` is what the user was doing, when it
    /// is more than an edit.
    pub fn follow(
        &mut self,
        files: &Workspace,
        change: &Change,
        reason: Option<ChangeKind>,
    ) -> Vec<ItemVersion> {
        let mut found = vec![];
        let mut ids: Vec<&String> = change.added.iter().chain(&change.changed).collect();
        if change.moved {
            // A move that leaves the content alone is in neither of those two lists.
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
            // A half-broken file: keep the last readable version to compare with once it recovers.
            if entry.problem.is_some() {
                continue;
            }
            let next = Seen::of(entry);
            let action = match self.0.get(id) {
                None => reason.unwrap_or(ChangeKind::Created),
                Some(old) => {
                    let moved = old.parent != next.parent;
                    if old.written == next.written && !moved {
                        // Only the order in the list changed, which is not worth a history entry.
                        // Keep the old version so the next edit still sees it is already in the
                        // history.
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

    /// Like [`Shadow::follow`], for callers that write files themselves and do not watch the
    /// folder: works out what changed on its own.
    pub fn catch_up(&mut self, files: &Workspace, reason: Option<ChangeKind>) -> Vec<ItemVersion> {
        let readable = || files.entries().filter(|entry| entry.problem.is_none());
        let added = readable().filter(|entry| !self.0.contains_key(&entry.id));
        let changed = readable().filter(|entry| self.0.contains_key(&entry.id));
        let gone = self.0.keys().filter(|id| files.get(id).is_err());
        let change = Change {
            added: added.map(|entry| entry.id.clone()).collect(),
            changed: changed.map(|entry| entry.id.clone()).collect(),
            removed: gone.cloned().collect(),
            moved: true,
            // Monitors are not part of the workspace change history.
            monitors: false,
        };
        self.follow(files, &change, reason)
    }
}
