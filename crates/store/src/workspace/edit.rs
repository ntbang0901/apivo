//! Every change the user makes from the app. Each one writes straight to disk and reads back what
//! it wrote, so the tree in memory never drifts from the files.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    slice,
    sync::Arc,
};

use super::{
    COLLECTIONS, DATASETS, ENVIRONMENTS, Entry, GLOBALS, MOCKS, Place, StoreError, Workspace,
    comments, disk,
    link::{Batch, Bonds, adopt_links},
    load, mock_files,
    naming::{COLLECTION_FILE, EXTENSION, FOLDER_FILE, MOCK_FILE, free_name, key, slug, taken},
};
use crate::{Doc, Kind, Tree};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The order written back for an item that had none. Sorts after every other item while JSON still
/// keeps it exact.
pub(super) const LAST: i64 = 1 << 52;
/// Gap between two neighboring items, so one can be inserted between them without editing other
/// files.
const STEP: i64 = 1000;

/// An item moved to the trash, with enough to put it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub place: Place,
    /// The file or folder now in the trash.
    pub path: PathBuf,
    /// Number of linked requests detached because their original was deleted.
    pub detached: usize,
}

/// Where an item used to be, to undo a move or reorder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Placed {
    id: String,
    parent: Option<String>,
    /// `null` when the file records no order, so the item sits last.
    #[ts(type = "number | null")]
    order: Option<i64>,
}

impl Workspace {
    pub fn add(&mut self, doc: Doc, place: &Place) -> Result<String, StoreError> {
        self.insert(&Tree::leaf(doc), place)
    }

    /// Adds an item with everything inside. IDs are kept, except ones already in the workspace.
    pub fn insert(&mut self, tree: &Tree, place: &Place) -> Result<String, StoreError> {
        let ids = self.insert_all(slice::from_ref(tree), place)?;
        Ok(ids.into_iter().next().unwrap_or_default())
    }

    /// Adds several items side by side. If one fails, none are added.
    pub fn insert_all(&mut self, trees: &[Tree], place: &Place) -> Result<Vec<String>, StoreError> {
        let Some(first) = trees.first() else {
            return Ok(vec![]);
        };
        let kind = first.doc.kind();
        for tree in trees {
            self.check_place(tree.doc.kind(), place)?;
            if top_shelf(tree.doc.kind()) != top_shelf(kind) {
                return Err(StoreError::Refused(
                    "collections, environments, datasets and mocks cannot go in the same place"
                        .into(),
                ));
            }
        }
        let mut used: HashSet<String> = self.entries.keys().cloned().collect();
        let trees = Tree::with_ids(trees, &mut |id| {
            let is_free = !id.is_empty() && !used.contains(id);
            let id = if is_free {
                id.to_owned()
            } else {
                crate::new_id()
            };
            used.insert(id.clone());
            id
        });
        let trees = adopt_links(trees, &self.entries);
        let order = self.make_room(kind, place, trees.len(), &[])?;
        let dir = self.children_dir(kind, place.parent.as_deref())?;
        disk::make_dir(&dir)?;
        let mut taken = taken(&dir);
        let mut homes = vec![];
        for (index, tree) in trees.iter().enumerate() {
            let kind = tree.doc.kind();
            let name = file_name(tree.doc.name(), kind, &taken);
            let home = dir.join(&name);
            // On a failure halfway, do not leave half a collection in the tree.
            let draft = disk::draft(&dir);
            let order = order + index as i64 * STEP;
            if let Err(error) = write_tree(tree, &draft, order, &mut disk::write)
                .and_then(|()| disk::relocate(&draft, &home))
            {
                for path in homes.iter().map(|(_, home)| home).chain([&draft]) {
                    let _ = disk::discard(path);
                }
                return Err(error);
            }
            taken.insert(key(&name));
            homes.push((kind, home));
        }
        self.graft(&homes, place.parent.as_deref())
            .inspect_err(|_| {
                for (_, home) in &homes {
                    let _ = disk::discard(home);
                }
            })
    }

    /// The files an empty workspace would have after adding these items, without touching disk.
    /// Paths are relative to the workspace folder, and `s1post.yaml` is not included.
    pub fn files_of(
        collections: Vec<Tree>,
        environments: Vec<Tree>,
        globals: Option<&Doc>,
    ) -> Result<Vec<(PathBuf, String)>, StoreError> {
        let mut files = vec![];
        let mut put = |path: &Path, text: &str| {
            files.push((path.to_owned(), text.to_owned()));
            Ok(())
        };
        let collections = adopt_links(collections, &HashMap::new());
        for (dir, trees) in [(COLLECTIONS, collections), (ENVIRONMENTS, environments)] {
            let mut taken = HashSet::new();
            for (index, tree) in trees.iter().enumerate() {
                let name = file_name(tree.doc.name(), tree.doc.kind(), &taken);
                let home = Path::new(dir).join(&name);
                write_tree(tree, &home, (index as i64 + 1) * STEP, &mut put)?;
                taken.insert(key(&name));
            }
        }
        if let Some(doc) = globals {
            let path = Path::new(GLOBALS).with_extension(EXTENSION);
            put(&path, &disk::encode(GLOBALS, STEP, doc)?)?;
        }
        Ok(files)
    }

    /// Overwrites one item. `expected` is the version the user was editing; if the disk differs,
    /// returns `Conflict` and writes nothing.
    pub fn save(
        &mut self,
        id: &str,
        doc: Doc,
        expected: Option<&str>,
    ) -> Result<String, StoreError> {
        let (entry, text) = self.check_save(id, &doc, expected, &Batch::new())?;
        let unchanged = disk::revision(text.as_bytes()) == entry.file;
        let path = self.rename_file(&entry, doc.name())?;
        let home = entry.home_at(&path);
        mock_files::write(home, &doc)?;
        if !unchanged && disk::read(&path).map_or(true, |old| old != text.as_bytes()) {
            disk::write(&path, &text)?;
        }
        mock_files::remove(&mock_files::dropped(home, &entry.doc, &doc));
        self.reload()?;
        Ok(self.get(id)?.revision.clone())
    }

    /// Overwrites a dataset file with exactly the text the user typed, keeping comments and layout.
    /// A broken file can be written too, since this is where it gets fixed.
    pub fn save_dataset_text(
        &mut self,
        id: &str,
        text: &str,
        expected: &str,
    ) -> Result<String, StoreError> {
        let entry = self.get(id)?.clone();
        if entry.kind != Kind::Dataset {
            return Err(StoreError::Refused("this item is not a dataset".into()));
        }
        self.check_unchanged(&entry, Some(expected))?;
        let doc = disk::dataset_in(text).map_err(|problem| {
            StoreError::Refused(match problem.line {
                Some(line) => format!("line {line}: {}", problem.message),
                None => problem.message,
            })
        })?;
        if let Some(problem) = doc.name_clash() {
            return Err(StoreError::Refused(problem));
        }
        let old = String::from_utf8_lossy(&disk::read(&entry.path)?).into_owned();
        let had = old.lines().any(|line| line.trim() == format!("id: {id}"));
        let given = doc.extra.get("id").and_then(serde_json::Value::as_str);
        // Changing the ID would break open tabs and everything that points to this dataset.
        if given.map_or(had, |given| given != id) {
            return Err(StoreError::Refused(format!(
                "keep the line `id: {id}` as it is"
            )));
        }
        let path = self.rename_file(&entry, &doc.name)?;
        disk::write(&path, text)?;
        self.reload()?;
        Ok(self.get(id)?.revision.clone())
    }

    /// Replaces the file content with exactly `written`, as it once was in a file. Unlike
    /// [`Workspace::save`], it does not infer which parts of a linked copy are its own, and it can
    /// overwrite a broken file.
    pub fn rewrite(&mut self, id: &str, written: &Doc) -> Result<(), StoreError> {
        let entry = self.get(id)?.clone();
        if entry.kind != written.kind() {
            return Err(StoreError::Refused(
                "the kind of an item cannot be changed".into(),
            ));
        }
        let path = match written.name() {
            "" => entry.path.clone(),
            name => self.rename_file(&entry, name)?,
        };
        let home = entry.home_at(&path);
        mock_files::write(home, written)?;
        let mut text = disk::encode(id, entry.order_or(STEP), written)?;
        if entry.kind == Kind::Dataset && entry.problem.is_none() {
            // The file may have just been renamed after the old name.
            let old = disk::read(&path)?;
            text = comments::carry(&String::from_utf8_lossy(&old), &text);
        }
        disk::write(&path, &text)?;
        mock_files::remove(&mock_files::dropped(home, &entry.doc, written));
        self.reload()?;
        Ok(())
    }

    /// The item about to be overwritten and its new file content, once it is sure it can be
    /// written. `batch` is what is written in the same go.
    pub(super) fn check_save(
        &self,
        id: &str,
        doc: &Doc,
        expected: Option<&str>,
        batch: &Batch<'_>,
    ) -> Result<(Entry, String), StoreError> {
        let entry = self.get(id)?.clone();
        if entry.kind != doc.kind() {
            return Err(StoreError::Refused(
                "the kind of an item cannot be changed".into(),
            ));
        }
        if let Some(problem) = &entry.problem {
            return Err(StoreError::Broken(problem.message.clone()));
        }
        self.check_unchanged(&entry, expected)?;
        let is_fresh = expected.is_none_or(|expected| expected == entry.revision);
        let own = self.own_part(id, doc.clone(), is_fresh, batch)?;
        let mut text = disk::encode(id, entry.order_or(STEP), &own)?;
        if entry.kind == Kind::Dataset {
            let old = disk::read(&entry.path)?;
            text = comments::carry(&String::from_utf8_lossy(&old), &text);
        }
        Ok((entry, text))
    }

    /// Moves several items to one place, keeping the order of `ids`. Returns the old position of
    /// every item that moved, to undo with [`Workspace::put_back`].
    pub fn relocate(&mut self, ids: &[String], place: &Place) -> Result<Vec<Placed>, StoreError> {
        let Some(first) = ids.first() else {
            return Ok(vec![]);
        };
        let kind = self.get(first)?.kind;
        for id in ids {
            let entry = self.get(id)?;
            self.check_place(entry.kind, place)?;
            let inside = |target: &str| self.lineage(target).iter().any(|entry| entry.id == *id);
            if place.parent.as_deref().is_some_and(inside) {
                return Err(StoreError::Refused(
                    "a folder cannot be moved into itself".into(),
                ));
            }
        }
        let siblings = self.siblings(place.parent.as_deref(), kind);
        let before: Vec<Placed> = siblings
            .iter()
            .chain(ids.iter().filter(|id| !siblings.contains(id)))
            .map(|id| Placed::of(&self.entries[id]))
            .collect();
        let order = self.make_room(kind, place, ids.len(), ids)?;
        let moved = ids.iter().enumerate().try_for_each(|(index, id)| {
            let order = order + index as i64 * STEP;
            self.carry(id, place.parent.as_deref(), order)
        });
        self.reload()?;
        if let Err(error) = moved {
            // After a half-done move the user cannot tell what went, so move everything back.
            self.put_back(&before)?;
            return Err(error);
        }
        Ok(before
            .into_iter()
            .filter(|old| self.get(&old.id).is_ok_and(|now| Placed::of(now) != *old))
            .collect())
    }

    /// Puts items back where they were. An item or old place that is gone is skipped.
    pub fn put_back(&mut self, places: &[Placed]) -> Result<(), StoreError> {
        for place in places {
            let Ok(entry) = self.get(&place.id) else {
                continue;
            };
            let kind = entry.kind;
            let target = Place {
                parent: place.parent.clone(),
                index: None,
            };
            let line = place.parent.as_deref().map(|id| self.lineage(id));
            let is_inside = line.is_some_and(|line| line.iter().any(|up| up.id == place.id));
            if is_inside || self.check_place(kind, &target).is_err() {
                continue;
            }
            self.carry(
                &place.id,
                place.parent.as_deref(),
                place.order.unwrap_or(LAST),
            )?;
            // The folder holding the next item may have just moved, so its new path is needed.
            if kind == Kind::Folder {
                self.reload()?;
            }
        }
        self.reload()?;
        Ok(())
    }

    /// An item that still exists but is not in the recorded place, because that place was deleted.
    pub fn is_away_from(&self, place: &Placed) -> bool {
        self.get(&place.id)
            .is_ok_and(|entry| entry.parent != place.parent)
    }

    /// Places an item in the folder of `parent`, with the given order.
    fn carry(&self, id: &str, parent: Option<&str>, order: i64) -> Result<(), StoreError> {
        let entry = self.get(id)?;
        let dir = self.children_dir(entry.kind, parent)?;
        let path = if entry.home().parent() == Some(dir.as_path()) {
            entry.path.clone()
        } else {
            let target = dir.join(file_name(entry.doc.name(), entry.kind, &taken(&dir)));
            disk::relocate(entry.home(), &target)?;
            entry.path_in(&target)
        };
        self.set_order(entry, &path, order)
    }

    /// Moves to the trash, including files inside that the app cannot read.
    pub fn remove(&mut self, id: &str, trash: &Path) -> Result<Removed, StoreError> {
        let entry = self.get(id)?.clone();
        if id == GLOBALS {
            return Err(StoreError::Refused("the globals cannot be deleted".into()));
        }
        let siblings = self.siblings(entry.parent.as_deref(), entry.kind);
        let place = Place {
            index: siblings.iter().position(|sibling| sibling == id),
            parent: entry.parent.clone(),
        };
        let name = entry.home().file_name().unwrap_or_default();
        let target = trash.join(crate::new_id()).join(name);
        let gone: HashSet<String> = self.ids_in(id).into_iter().collect();
        let copies = self.copies_outside(&gone);
        self.bonds(&gone, &copies).write(&target)?;
        // Detach first, delete after: stopping halfway still leaves linked requests with all their
        // text.
        let moved = copies
            .iter()
            .try_for_each(|copy| self.cut_loose(copy))
            .and_then(|()| disk::relocate(entry.home(), &target));
        if let Err(error) = moved {
            for copy in &copies {
                let _ = self.write_raw(copy, &copy.raw);
            }
            self.reload()?;
            return Err(error);
        }
        if copies.is_empty() {
            self.prune(id);
        } else {
            self.reload()?;
        }
        Ok(Removed {
            id: entry.id.clone(),
            kind: entry.kind,
            name: entry.doc.name().to_owned(),
            place,
            path: target,
            detached: copies.len(),
        })
    }

    /// Brings an item back from the trash. If the old place is gone, the caller has to pick
    /// another.
    pub fn restore(&mut self, removed: &Removed, place: &Place) -> Result<String, StoreError> {
        self.check_place(removed.kind, place)?;
        let bonds = Bonds::read(&removed.path);
        let order = self.make_room(removed.kind, place, 1, &[])?;
        let dir = self.children_dir(removed.kind, place.parent.as_deref())?;
        let stem = free_name(&removed.name, &taken(&dir));
        let target = if removed.kind.has_directory() {
            dir.join(stem)
        } else {
            dir.join(stem).with_extension(EXTENSION)
        };
        disk::relocate(&removed.path, &target)?;
        let mut entry = load::read_file(removed.kind, &path_in(removed.kind, &target))?;
        if entry.id.is_empty() {
            entry.id.clone_from(&removed.id);
        }
        self.set_order(&entry, &entry.path, order)?;
        let ids = self.graft(&[(removed.kind, target)], place.parent.as_deref())?;
        self.mend(&bonds)?;
        Ok(ids.into_iter().next().unwrap_or_default())
    }

    /// The copy goes right after the original.
    pub fn duplicate(&mut self, id: &str, name: &str) -> Result<String, StoreError> {
        self.duplicate_edited(id, name, &BTreeMap::new())
    }

    /// Like `duplicate`, but an item found in `edited` is copied from there instead of from the
    /// file.
    pub fn duplicate_edited(
        &mut self,
        id: &str,
        name: &str,
        edited: &BTreeMap<String, Doc>,
    ) -> Result<String, StoreError> {
        let entry = self.get(id)?;
        let siblings = self.siblings(entry.parent.as_deref(), entry.kind);
        let place = Place {
            parent: entry.parent.clone(),
            index: siblings
                .iter()
                .position(|sibling| sibling == id)
                .map(|at| at + 1),
        };
        let mut tree = self.tree(id)?;
        tree.overlay(edited);
        let mut copies = Tree::with_new_ids(&[tree]);
        for copy in &mut copies {
            Arc::make_mut(&mut copy.doc).set_name(name);
        }
        let original = self.get(id)?;
        let mock = (original.kind == Kind::Mock).then(|| original.home().to_owned());
        let ids = self.insert_all(&copies, &place)?;
        let copy = ids.into_iter().next().unwrap_or_default();
        if let Some(from) = mock {
            let to = self.get(&copy)?.home().to_owned();
            if let Err(source) = mock_files::carry_mock_files(&from, &to) {
                let _ = fs::remove_dir_all(&to);
                self.reload()?;
                return Err(StoreError::Io { path: to, source });
            }
            self.reload()?;
        }
        Ok(copy)
    }

    pub(super) fn check_place(&self, kind: Kind, place: &Place) -> Result<(), StoreError> {
        let parent = match &place.parent {
            Some(id) => Some(self.get(id)?.kind),
            None => None,
        };
        let fits = matches!(
            (kind, parent),
            (
                Kind::Collection | Kind::Environment | Kind::Dataset | Kind::Mock,
                None
            ) | (
                Kind::Folder | Kind::Request | Kind::WebSocket | Kind::Grpc,
                Some(Kind::Collection | Kind::Folder)
            )
        );
        if fits {
            Ok(())
        } else {
            Err(StoreError::Refused(
                match kind {
                    Kind::Collection => "a collection can only be at the outermost level",
                    Kind::Environment => "an environment cannot be inside a collection",
                    Kind::Dataset => "a dataset cannot be inside a collection",
                    Kind::Mock => "a mock cannot be inside a collection",
                    Kind::Folder | Kind::Request | Kind::WebSocket | Kind::Grpc => {
                        "requests and folders must be inside a collection"
                    }
                }
                .into(),
            ))
        }
    }

    pub(super) fn check_unchanged(
        &self,
        entry: &Entry,
        expected: Option<&str>,
    ) -> Result<(), StoreError> {
        let mut bytes = match entry.path.exists() {
            true => disk::read(&entry.path)?,
            false => vec![],
        };
        if entry.kind == Kind::Mock {
            bytes = mock_files::combined(&entry.path, bytes);
        }
        let on_disk = disk::revision(&bytes);
        // Only the original changing is fine: the parts that follow it are not in this file.
        let stale =
            expected.is_some_and(|expected| expected.split('.').next() != Some(&entry.file));
        if stale || on_disk != entry.file {
            return Err(StoreError::Conflict {
                id: entry.id.clone(),
            });
        }
        Ok(())
    }

    /// The folder holding the children of a place.
    pub(super) fn children_dir(
        &self,
        kind: Kind,
        parent: Option<&str>,
    ) -> Result<PathBuf, StoreError> {
        Ok(match parent {
            Some(id) => self.get(id)?.home().to_owned(),
            None if kind == Kind::Environment => self.root.join(ENVIRONMENTS),
            None if kind == Kind::Dataset => self.root.join(DATASETS),
            None if kind == Kind::Mock => self.root.join(MOCKS),
            None => self.root.join(COLLECTIONS),
        })
    }

    /// Finds room for `count` items and returns the order of the first. When there is none,
    /// renumbers the siblings. `moving` is the items about to leave their current spot.
    fn make_room(
        &mut self,
        kind: Kind,
        place: &Place,
        count: usize,
        moving: &[String],
    ) -> Result<i64, StoreError> {
        let moving: HashSet<&String> = moving.iter().collect();
        let all = self.siblings(place.parent.as_deref(), kind);
        let at = place.index.unwrap_or(all.len()).min(all.len());
        // `index` counts on the list the user sees, and the items about to move will not stay in
        // it.
        let before = all[..at].iter().filter(|id| !moving.contains(id)).count();
        let staying: Vec<Entry> = all
            .iter()
            .filter(|id| !moving.contains(id))
            .map(|id| self.entries[id].clone())
            .collect();
        drop(moving);
        let count = count as i64;
        let previous = before.checked_sub(1).map_or(0, |at| staying[at].order);
        let next = staying.get(before).map(|entry| entry.order);
        let fits = previous < i64::MAX - (count + 1) * STEP
            && next.is_none_or(|next| next > previous && next - previous > count * STEP);
        if fits {
            return Ok(previous + STEP);
        }
        if let Some(next) = next
            && previous < i64::MAX - STEP
            && next > previous
            && count == 1
            && next - previous > 1
        {
            return Ok(previous + (next - previous).min(2 * STEP) / 2);
        }
        for (index, entry) in staying.iter().enumerate() {
            let shift = if index >= before { count } else { 0 };
            self.set_order(entry, &entry.path, (index as i64 + 1 + shift) * STEP)?;
        }
        self.reload()?;
        Ok((before as i64 + 1) * STEP)
    }

    fn set_order(&self, entry: &Entry, path: &Path, order: i64) -> Result<(), StoreError> {
        // A broken file cannot be rewritten. It stays at the end of the list until it is fixed.
        if entry.problem.is_some() || (entry.order == order && entry.path == path) {
            return Ok(());
        }
        disk::write(path, &disk::encode(&entry.id, order, &entry.raw)?)
    }

    /// Replaces the file content while keeping ID and order.
    pub(super) fn write_raw(&self, entry: &Entry, raw: &Doc) -> Result<(), StoreError> {
        let text = disk::encode(&entry.id, entry.order_or(STEP), raw)?;
        disk::write(&entry.path, &text)
    }

    fn ids_in(&self, id: &str) -> Vec<String> {
        let mut found = vec![id.to_owned()];
        let mut at = 0;
        while let Some(id) = found.get(at) {
            let children = self.entries.get(id).map(|entry| entry.children.clone());
            found.extend(children.unwrap_or_default());
            at += 1;
        }
        found
    }

    /// Renames the file to match the item's new name. Returns the path afterwards.
    pub(super) fn rename_file(&self, entry: &Entry, name: &str) -> Result<PathBuf, StoreError> {
        let home = entry.home();
        if entry.id == GLOBALS || slug(name) == slug(entry.doc.name()) || !home.exists() {
            return Ok(entry.path.clone());
        }
        let Some(dir) = home.parent() else {
            return Ok(entry.path.clone());
        };
        // Its own file name is not a name someone else is holding.
        let own = home.file_name().map(|name| key(Path::new(name)));
        let mut others = taken(dir);
        if let Some(own) = &own {
            others.remove(own);
        }
        let stem = free_name(name, &others);
        if own.as_ref() == Some(&stem) {
            return Ok(entry.path.clone());
        }
        let target = if entry.kind.has_directory() {
            dir.join(stem)
        } else {
            dir.join(stem).with_extension(EXTENSION)
        };
        disk::relocate(home, &target)?;
        Ok(entry.path_in(&target))
    }
}

impl Entry {
    /// What stands for the item on disk: the folder for a collection or folder, the file for other
    /// kinds.
    pub(super) fn home(&self) -> &Path {
        self.home_at(&self.path)
    }

    /// Like [`Entry::home`], when the item's file is at `path`.
    pub(super) fn home_at<'a>(&self, path: &'a Path) -> &'a Path {
        if self.kind.has_directory() {
            path.parent().unwrap_or(path)
        } else {
            path
        }
    }

    /// The item's file when its `home` is somewhere else.
    pub(super) fn path_in(&self, home: &Path) -> PathBuf {
        path_in(self.kind, home)
    }

    pub(super) fn order_or(&self, fallback: i64) -> i64 {
        if self.order == i64::MAX {
            fallback
        } else {
            self.order
        }
    }
}

impl Placed {
    fn of(entry: &Entry) -> Self {
        Self {
            id: entry.id.clone(),
            parent: entry.parent.clone(),
            order: Some(entry.order).filter(|order| *order != i64::MAX),
        }
    }
}

pub(super) fn path_in(kind: Kind, home: &Path) -> PathBuf {
    match kind {
        Kind::Collection => home.join(COLLECTION_FILE),
        Kind::Folder => home.join(FOLDER_FILE),
        Kind::Mock => home.join(MOCK_FILE),
        Kind::Request | Kind::Environment | Kind::Dataset | Kind::WebSocket | Kind::Grpc => {
            home.to_owned()
        }
    }
}

/// The four top-level shelves, one folder each.
fn top_shelf(kind: Kind) -> Kind {
    match kind {
        Kind::Environment | Kind::Dataset | Kind::Mock => kind,
        Kind::Collection | Kind::Folder | Kind::Request | Kind::WebSocket | Kind::Grpc => {
            Kind::Collection
        }
    }
}

pub(super) fn file_name(name: &str, kind: Kind, taken: &HashSet<String>) -> PathBuf {
    let stem = free_name(name, taken);
    if kind.has_directory() {
        stem.into()
    } else {
        format!("{stem}.{EXTENSION}").into()
    }
}

/// Writes a tree into `home`, where there is nothing yet. `put` receives each file.
fn write_tree(
    tree: &Tree,
    home: &Path,
    order: i64,
    put: &mut impl FnMut(&Path, &str) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let text = disk::encode(&tree.id, order, &tree.doc)?;
    match tree.doc.kind() {
        Kind::Collection => put(&home.join(COLLECTION_FILE), &text)?,
        Kind::Folder => put(&home.join(FOLDER_FILE), &text)?,
        Kind::Mock => {
            for (file, code) in mock_files::texts(&tree.doc)? {
                put(&home.join(file), code)?;
            }
            return put(&home.join(MOCK_FILE), &text);
        }
        Kind::Request | Kind::Environment | Kind::Dataset | Kind::WebSocket | Kind::Grpc => {
            return put(home, &text);
        }
    }
    let mut taken = HashSet::new();
    for (index, child) in tree.children.iter().enumerate() {
        let name = file_name(child.doc.name(), child.doc.kind(), &taken);
        write_tree(child, &home.join(&name), (index as i64 + 1) * STEP, put)?;
        taken.insert(key(&name));
    }
    Ok(())
}
