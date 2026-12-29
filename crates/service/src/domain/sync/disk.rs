//! The disk of an open workspace as sync sees it. Built for one holding of the file lock.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use apivo_local::{SyncRow, now};
use apivo_store::{Content, GLOBALS, StoreError, Workspace, settle_files};
use apivo_sync::{Beside, Delta, Disk, Node, Snapshot, State, Tracked, Trouble};

use super::{removed, rows};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        agent,
        trash::{self, TrashReason},
    },
};

/// What is remembered between lock holdings.
#[derive(Default)]
pub(crate) struct Memory {
    pub tracked: Tracked,
    /// Items with a base version, and the paths stored for them.
    paths: HashMap<String, Option<PathBuf>>,
}

/// Monitors removed by sync sit with those users delete, so they restore the same way. Definition
/// files keep their last copy in the app data directory, for `sync.restoreFile`.
fn put_away(ctx: &Ctx, files: &mut Workspace, id: &str, beside: &Beside) -> Result<(), Trouble> {
    let workspace = ctx.space().map_err(trouble)?.id.clone();
    match beside {
        Beside::Monitor => {
            let (text, path) = files.take_monitor(id).map_err(store_trouble)?;
            ctx.db()
                .bin_monitor(&workspace, id, &text, &path, now())
                .map_err(trouble)
        }
        Beside::File(path) => {
            let from = files.shared_file(path).map_err(store_trouble)?;
            let kept = removed::place(&ctx.app, &workspace, id);
            let copied = fs::create_dir_all(kept.parent().unwrap_or(&kept))
                .and_then(|()| fs::copy(&from, &kept).map(drop));
            copied.map_err(|error| {
                Trouble::Failed(format!("could not keep a copy of {path}: {error}"))
            })?;
            files.remove_shared(path).map_err(store_trouble)
        }
    }
}

pub(crate) struct AppDisk<'a> {
    ctx: &'a Ctx,
    files: &'a mut Workspace,
    memory: &'a mut Memory,
    /// ID, whether for losing view access, and who deleted.
    leaving: Vec<(String, bool, String)>,
    written: Vec<PathBuf>,
    /// Scripts of agents nobody has reviewed, as of the last snapshot. On another machine they would
    /// run as anyone's own.
    unreviewed: HashSet<Vec<u8>>,
}

fn trouble(error: impl Into<ApiError>) -> Trouble {
    Trouble::Failed(error.into().message)
}

fn store_trouble(error: StoreError) -> Trouble {
    match error {
        StoreError::Conflict { .. } => Trouble::Changed,
        error => trouble(error),
    }
}

impl<'a> AppDisk<'a> {
    pub fn new(ctx: &'a Ctx, files: &'a mut Workspace, memory: &'a mut Memory) -> Self {
        Self {
            ctx,
            files,
            memory,
            leaving: vec![],
            written: vec![],
            unreviewed: HashSet::new(),
        }
    }

    /// Removes an item as if the user deleted it, such as a just undone copy.
    pub fn throw_own(&mut self, id: &str) -> Result<(), Trouble> {
        let own = self.memory.tracked.store_id(id).to_owned();
        let folder = trash::folder(self.ctx).map_err(trouble)?;
        let (thrown, error) = trash::throw(self.files, &[own], &folder);
        trash::remember(self.ctx, &thrown).map_err(trouble)?;
        error.map_or(Ok(()), |error| Err(store_trouble(error)))
    }

    /// When the item's file was last written, milliseconds.
    pub fn changed_at(&self, id: &str) -> Option<i64> {
        let entry = self.files.get(self.memory.tracked.store_id(id)).ok()?;
        let written = fs::metadata(&entry.path).ok()?.modified().ok()?;
        let since = written.duration_since(UNIX_EPOCH).ok()?;
        i64::try_from(since.as_millis()).ok()
    }

    /// Where the item was the last time it could be read, from the workspace root.
    fn last_place(&self, id: &str) -> Option<&Path> {
        self.memory.paths.get(id)?.as_deref()
    }

    fn workspace(&self) -> Result<String, Trouble> {
        Ok(self.ctx.space().map_err(trouble)?.id.clone())
    }

    /// Removes what must leave. Only the outermost item of each branch, so the branch can be
    /// recovered.
    fn clear_out(&mut self) -> Result<(), Trouble> {
        let leaving = std::mem::take(&mut self.leaving);
        let tracked = &mut self.memory.tracked;
        let ids: HashSet<String> = (leaving.iter())
            .map(|(id, ..)| tracked.store_id(id).to_owned())
            .collect();
        let folder = trash::folder(self.ctx).map_err(trouble)?;
        let mut thrown = vec![];
        for (id, unseen, by) in leaving {
            let own = tracked.store_id(&id).to_owned();
            if let Some(beside) = tracked.beside(&own) {
                tracked.untouched(self.files, &own).map_err(store_trouble)?;
                put_away(self.ctx, self.files, &own, &beside)?;
                continue;
            }
            let Ok(entry) = self.files.get(&own) else {
                continue;
            };
            if entry.parent.as_ref().is_some_and(|up| ids.contains(up)) {
                continue;
            }
            if own == GLOBALS {
                tracked
                    .remove(self.files, &id, &folder)
                    .map_err(store_trouble)?;
                continue;
            }
            tracked.untouched(self.files, &own).map_err(store_trouble)?;
            let reason = if unseen {
                TrashReason::Unseen
            } else {
                TrashReason::Remote { by }
            };
            let (gone, error) = trash::throw_away(self.files, &own, &folder, &reason);
            thrown.extend(gone);
            if let Some(error) = error {
                return Err(store_trouble(error));
            }
        }
        if !thrown.is_empty() {
            trash::remember(self.ctx, &thrown).map_err(trouble)?;
        }
        Ok(())
    }
}

impl Disk for AppDisk<'_> {
    fn snapshot(&mut self) -> Result<Snapshot, Trouble> {
        let found = self.memory.tracked.snapshot(self.files);
        let found = found.map_err(store_trouble)?;
        let workspace = self.workspace()?;
        self.unreviewed = agent::unreviewed(self.ctx.db(), &workspace).map_err(trouble)?;
        Ok(found)
    }

    fn put(&mut self, id: &str, node: &Node) -> Result<(), Trouble> {
        let path = self
            .memory
            .tracked
            .put(self.files, id, node)
            .map_err(store_trouble)?;
        self.written.push(path);
        Ok(())
    }

    fn trash(&mut self, id: &str, aside: bool, by: &str) -> Result<(), Trouble> {
        self.leaving.push((id.to_owned(), aside, by.to_owned()));
        Ok(())
    }

    fn is_blocked(&self, id: &str, content: &Content) -> bool {
        Tracked::is_blocked(self.files, content, self.last_place(id))
    }

    fn is_behind_link(&self, id: &str, content: &Content) -> bool {
        Tracked::is_behind_link(self.files, content, self.last_place(id))
    }

    fn waits(&self, node: &Node, shared: Option<&Content>) -> bool {
        !self.unreviewed.is_empty() && agent::adds_any_of(&self.unreviewed, &node.content, shared)
    }

    fn settle(&mut self) -> Result<(), Trouble> {
        self.clear_out()?;
        settle_files(&std::mem::take(&mut self.written)).map_err(store_trouble)?;
        // Linked copies take in the original's parts just received.
        self.files.reload().map(drop).map_err(store_trouble)
    }

    fn load(&mut self) -> Result<State, Trouble> {
        let workspace = self.workspace()?;
        let rows = self.ctx.db().sync_rows(&workspace).map_err(trouble)?;
        let (state, paths) = rows::state(rows).map_err(trouble)?;
        let at: HashMap<&String, &PathBuf> = paths.iter().map(|(path, id)| (id, path)).collect();
        self.memory.paths = (state.base.keys())
            .map(|id| (id.clone(), at.get(id).map(|path| (*path).clone())))
            .collect();
        self.memory.tracked = Tracked::new(paths);
        Ok(state)
    }

    fn commit(&mut self, change: &Delta) -> Result<(), Trouble> {
        let workspace = self.workspace()?;
        let mut rows = rows::changes(change).map_err(trouble)?;
        for (id, base) in &change.base {
            match base {
                Some(_) => drop(self.memory.paths.entry(id.clone()).or_default()),
                None => drop(self.memory.paths.remove(id)),
            }
        }
        self.memory.tracked.learn(self.files);
        let now: HashMap<&String, &PathBuf> = (self.memory.tracked.paths().iter())
            .map(|(path, id)| (id, path))
            .collect();
        for (id, stored) in &mut self.memory.paths {
            let path = now.get(id).map(|path| (*path).clone());
            if path.is_some() && *stored != path {
                stored.clone_from(&path);
                rows.push(SyncRow::Path {
                    item: id.clone(),
                    path: path.map(|path| path.to_string_lossy().into_owned()),
                });
            }
        }
        self.ctx.db().write_sync(&workspace, &rows).map_err(trouble)
    }

    fn unsure(&self) -> bool {
        self.memory.tracked.unsure()
    }

    fn explained(&mut self, ids: &[String]) -> Result<BTreeSet<String>, Trouble> {
        let workspace = self.workspace()?;
        let mut gone = trash::removed_here(&self.ctx.app, &workspace).map_err(trouble)?;
        for row in self.ctx.db().monitor_rows(&workspace).map_err(trouble)? {
            if row.removed.is_some() {
                gone.insert(row.monitor);
            }
        }
        let hub = self.ctx.app.sync();
        Ok(ids
            .iter()
            .filter(|id| gone.contains(*id) || hub.was_purged(&workspace, id))
            .cloned()
            .collect())
    }
}
