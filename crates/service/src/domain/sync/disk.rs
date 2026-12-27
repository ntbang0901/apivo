//! Đĩa của một workspace đang mở, như máy đồng bộ nhìn thấy. Dựng ra cho đúng một lần giữ khóa file.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::PathBuf,
    time::UNIX_EPOCH,
};

use s1post_local::SyncRow;
use s1post_store::{GLOBALS, StoreError, Workspace, settle_files};
use s1post_sync::{Delta, Disk, Node, Snapshot, State, Tracked, Trouble};

use super::rows;
use crate::{
    ApiError,
    ctx::Ctx,
    domain::trash::{self, TrashReason},
};

/// Những gì nhớ được giữa các lần giữ khóa.
#[derive(Default)]
pub(crate) struct Memory {
    pub tracked: Tracked,
    /// Những phần tử có bản nền, và đường dẫn đã cất cho chúng.
    paths: HashMap<String, Option<PathBuf>>,
}

pub(crate) struct AppDisk<'a> {
    ctx: &'a Ctx,
    files: &'a mut Workspace,
    memory: &'a mut Memory,
    /// ID, có phải vì hết quyền xem, người xóa.
    leaving: Vec<(String, bool, String)>,
    written: Vec<PathBuf>,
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
        }
    }

    /// Cất một phần tử như người dùng tự xóa, ví dụ bản chép vừa hoàn tác.
    pub fn throw_own(&mut self, id: &str) -> Result<(), Trouble> {
        let own = self.memory.tracked.store_id(id).to_owned();
        let folder = trash::folder(self.ctx).map_err(trouble)?;
        let (thrown, error) = trash::throw(self.files, &[own], &folder);
        trash::remember(self.ctx, &thrown).map_err(trouble)?;
        error.map_or(Ok(()), |error| Err(store_trouble(error)))
    }

    /// Lúc file của phần tử được ghi lần cuối, mili giây.
    pub fn changed_at(&self, id: &str) -> Option<i64> {
        let entry = self.files.get(self.memory.tracked.store_id(id)).ok()?;
        let written = fs::metadata(&entry.path).ok()?.modified().ok()?;
        let since = written.duration_since(UNIX_EPOCH).ok()?;
        i64::try_from(since.as_millis()).ok()
    }

    fn workspace(&self) -> Result<String, Trouble> {
        Ok(self.ctx.space().map_err(trouble)?.id.clone())
    }

    /// Cất những thứ phải rời đi. Chỉ cất phần tử ngoài cùng của mỗi nhánh, để lấy lại được cả nhánh.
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
        self.memory
            .tracked
            .snapshot(self.files)
            .map_err(store_trouble)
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

    fn settle(&mut self) -> Result<(), Trouble> {
        self.clear_out()?;
        settle_files(&std::mem::take(&mut self.written)).map_err(store_trouble)?;
        // Các bản liên kết ghép lại phần của bản gốc vừa nhận về.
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
        let gone = trash::removed_here(&self.ctx.app, &workspace).map_err(trouble)?;
        let hub = self.ctx.app.sync();
        Ok(ids
            .iter()
            .filter(|id| gone.contains(*id) || hub.was_purged(&workspace, id))
            .cloned()
            .collect())
    }
}
