//! Reading the whole folder into a tree.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use super::{
    COLLECTIONS, Change, DATASETS, ENVIRONMENTS, Entry, FORMAT, GLOBALS, MOCKS, Manifest, Removed,
    StoreError, Workspace, comments,
    disk::{self, Loaded},
    link, manifest_in, mock_files,
    monitor::read_monitors,
    naming::{COLLECTION_FILE, EXTENSION, FOLDER_FILE, MOCK_FILE},
};
use crate::{
    CollectionDoc, DatasetDoc, Doc, EnvironmentDoc, FolderDoc, GrpcDoc, Kind, LinkPart, MockDoc,
    RequestDoc, WebSocketDoc, tree::may_be_path_id,
};

/// A file without a recorded order sorts after those that have one.
const LAST: i64 = i64::MAX;

/// Modification time and length of a file, so the next read can skip unchanged files. For a mock,
/// the second number is a hash of the length and modification time of every file in the folder.
pub(super) type Stamp = Option<(SystemTime, u64)>;

impl Workspace {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let root = root.into();
        let manifest = Self::read_manifest(&root)?;
        let mut workspace = Self {
            root,
            manifest,
            entries: HashMap::new(),
            collections: vec![],
            environments: vec![],
            monitors: vec![],
            datasets: vec![],
            mocks: vec![],
            unseen: Change::default(),
        };
        workspace.reload()?;
        workspace.take_change();
        Ok(workspace)
    }

    /// Reads only `apivo.yaml`, to know the name and color without reading the whole workspace.
    pub fn read_manifest(root: &Path) -> Result<Manifest, StoreError> {
        let path = root.join(manifest_in(root));
        let bytes = disk::read(&path)?;
        let text = String::from_utf8_lossy(&bytes);
        let manifest: Manifest = disk::parse(&text).map_err(|problem| {
            StoreError::Broken(format!("{}: {}", path.display(), problem.message))
        })?;
        let format = manifest.format.max(manifest.earlier_format);
        if format > FORMAT {
            return Err(StoreError::Newer(format));
        }
        Ok(manifest)
    }

    /// Reads `apivo.yaml` again, for example after Git pulls a new version. `true` when it differs
    /// from the one held.
    pub fn reload_manifest(&mut self) -> Result<bool, StoreError> {
        let manifest = Self::read_manifest(&self.root)?;
        let changed = manifest != self.manifest;
        self.manifest = manifest;
        Ok(changed)
    }

    /// Looks at an item in the trash as a workspace holding only it, without bringing it back.
    pub fn peek(removed: &Removed) -> Result<Self, StoreError> {
        let root = removed.path.parent().unwrap_or(&removed.path).to_owned();
        let mut scan = Scan {
            root: root.clone(),
            old: HashMap::new(),
            entries: HashMap::new(),
            examples: HashSet::new(),
        };
        let id = scan.element(removed.kind, &removed.path, None)?;
        let mut entries = scan.entries;
        link::join(&mut entries);
        let mut workspace = Self {
            root,
            manifest: Manifest::default(),
            entries,
            collections: vec![id],
            environments: vec![],
            monitors: vec![],
            datasets: vec![],
            mocks: vec![],
            unseen: Change::default(),
        };
        workspace.show_kept(link::Bonds::read(&removed.path));
        Ok(workspace)
    }

    /// Reads again the files that changed on disk and reports what differs.
    pub fn reload(&mut self) -> Result<Change, StoreError> {
        let mut scan = Scan {
            root: self.root.clone(),
            old: self
                .entries
                .values()
                .map(|entry| (entry.path.clone(), entry))
                .collect(),
            entries: HashMap::new(),
            examples: HashSet::new(),
        };
        let collections = scan.collections()?;
        let environments = scan.environments()?;
        let datasets = scan.datasets()?;
        let mocks = scan.mocks()?;
        scan.globals()?;
        let monitors = read_monitors(&self.root)?;
        let mut entries = scan.entries;
        link::join(&mut entries);

        let mut change = Change::default();
        for (id, entry) in &entries {
            match self.entries.get(id) {
                None => change.added.push(id.clone()),
                Some(old) if old.revision != entry.revision => change.changed.push(id.clone()),
                Some(_) => {}
            }
            let same_place = self
                .entries
                .get(id)
                .is_none_or(|old| old.parent == entry.parent && old.children == entry.children);
            change.moved |= !same_place;
        }
        change.removed = self
            .entries
            .keys()
            .filter(|id| !entries.contains_key(*id))
            .cloned()
            .collect();
        change.moved |= self.collections != collections
            || self.environments != environments
            || self.datasets != datasets
            || self.mocks != mocks;
        change.added.sort();
        change.changed.sort();
        change.removed.sort();
        change.monitors = monitors != self.monitors;
        self.monitors = monitors;
        self.entries = entries;
        self.collections = collections;
        self.environments = environments;
        self.datasets = datasets;
        self.mocks = mocks;
        self.unseen.add(&change);
        Ok(change)
    }

    /// Takes in items just placed at `homes`, reading only those places. Reading the whole
    /// workspace after every addition would make importing a few hundred collections take minutes.
    pub(super) fn graft(
        &mut self,
        homes: &[(Kind, PathBuf)],
        parent: Option<&str>,
    ) -> Result<Vec<String>, StoreError> {
        let Some((kind, _)) = homes.first() else {
            return Ok(vec![]);
        };
        let mut scan = Scan {
            root: self.root.clone(),
            old: HashMap::new(),
            entries: HashMap::new(),
            examples: HashSet::new(),
        };
        let ids = homes
            .iter()
            .map(|(kind, home)| scan.element(*kind, home, parent))
            .collect::<Result<Vec<_>, _>>()?;
        let mut found = scan.entries;
        if self.is_tangled(&found) {
            self.reload()?;
            let id_at = |home: &Path| {
                let entry = self.entries.values().find(|entry| entry.home() == home);
                entry.map(|entry| entry.id.clone())
            };
            return homes
                .iter()
                .zip(ids)
                .map(|((_, home), id)| id_at(home).ok_or(StoreError::NotFound(id)))
                .collect();
        }
        link::join(&mut found);
        let mut change = Change {
            added: found.keys().cloned().collect(),
            moved: true,
            ..Change::default()
        };
        change.added.sort();
        self.entries.extend(found);
        let mut siblings = self.siblings(parent, *kind).to_vec();
        siblings.extend(ids.iter().cloned());
        self.arrange(parent, *kind, siblings);
        self.unseen.add(&change);
        Ok(ids)
    }

    /// Whether the items just read involve ones already here. Which file keeps the ID when two
    /// share one, and which linked requests change along, only a full read can tell.
    fn is_tangled(&self, found: &HashMap<String, Entry>) -> bool {
        let origin = |entry: &Entry| link::link_of(&entry.raw).map(|link| link.to.clone());
        let follows_new = |entry: &Entry| origin(entry).is_some_and(|to| found.contains_key(&to));
        let examples: HashSet<&str> = (found.values())
            .flat_map(|entry| example_ids(&entry.raw))
            .collect();
        let shares_example =
            |entry: &Entry| example_ids(&entry.raw).any(|id| examples.contains(id));
        (!examples.is_empty() && self.entries.values().any(shares_example))
            || found.keys().any(|id| self.entries.contains_key(id))
            || found
                .values()
                .any(|entry| origin(entry).is_some() && !follows_new(entry))
            || self.entries.values().any(follows_new)
    }

    /// Removes from the tree an item that just left the disk, with everything inside.
    pub(super) fn prune(&mut self, id: &str) {
        let Some(entry) = self.entries.get(id) else {
            return;
        };
        let (parent, kind) = (entry.parent.clone(), entry.kind);
        let mut siblings = self.siblings(parent.as_deref(), kind).to_vec();
        siblings.retain(|sibling| sibling != id);
        self.arrange(parent.as_deref(), kind, siblings);
        let mut change = Change {
            moved: true,
            ..Change::default()
        };
        let mut waiting = vec![id.to_owned()];
        while let Some(id) = waiting.pop() {
            if let Some(entry) = self.entries.remove(&id) {
                waiting.extend(entry.children);
                change.removed.push(id);
            }
        }
        change.removed.sort();
        self.unseen.add(&change);
    }

    pub(super) fn arrange(&mut self, parent: Option<&str>, kind: Kind, ids: Vec<String>) {
        let ids = sorted(&self.entries, ids);
        match parent {
            Some(id) => {
                if let Some(entry) = self.entries.get_mut(id) {
                    entry.children = ids;
                }
            }
            None if kind == Kind::Environment => self.environments = ids,
            None if kind == Kind::Dataset => self.datasets = ids,
            None if kind == Kind::Mock => self.mocks = ids,
            None => self.collections = ids,
        }
    }
}

/// Equal orders sort by ID, not by path: file names differ between machines.
pub(super) fn sorted(entries: &HashMap<String, Entry>, mut ids: Vec<String>) -> Vec<String> {
    ids.sort_by(|a, b| (entries[a].order, a).cmp(&(entries[b].order, b)));
    ids
}

struct Scan<'a> {
    root: PathBuf,
    old: HashMap<PathBuf, &'a Entry>,
    entries: HashMap<String, Entry>,
    /// IDs of the examples already read.
    examples: HashSet<String>,
}

impl Scan<'_> {
    fn collections(&mut self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        for dir in list(&self.root.join(COLLECTIONS))?.dirs {
            found.push(self.group(Kind::Collection, &dir, None)?);
        }
        Ok(sorted(&self.entries, found))
    }

    /// A collection or folder: a directory where each file is a request.
    fn group(
        &mut self,
        kind: Kind,
        dir: &Path,
        parent: Option<&str>,
    ) -> Result<String, StoreError> {
        let file = match kind {
            Kind::Collection => COLLECTION_FILE,
            _ => FOLDER_FILE,
        };
        let id = self.file(kind, &dir.join(file), parent)?;
        let inside = list(dir)?;
        let mut children = vec![];
        for path in inside.files {
            let name = path.file_name().unwrap_or_default();
            if name != COLLECTION_FILE && name != FOLDER_FILE {
                children.push(self.file(Kind::Request, &path, Some(&id))?);
            }
        }
        for dir in inside.dirs {
            children.push(self.group(Kind::Folder, &dir, Some(&id))?);
        }
        let children = sorted(&self.entries, children);
        if let Some(entry) = self.entries.get_mut(&id) {
            entry.children = children;
        }
        Ok(id)
    }

    /// Reads an item by where it sits on disk: its own folder, or its own file.
    fn element(
        &mut self,
        kind: Kind,
        home: &Path,
        parent: Option<&str>,
    ) -> Result<String, StoreError> {
        match kind {
            Kind::Collection | Kind::Folder => self.group(kind, home, parent),
            Kind::Mock => self.file(kind, &home.join(MOCK_FILE), parent),
            Kind::Request | Kind::Environment | Kind::Dataset | Kind::WebSocket | Kind::Grpc => {
                self.file(kind, home, parent)
            }
        }
    }

    fn environments(&mut self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        for path in list(&self.root.join(ENVIRONMENTS))?.files {
            found.push(self.file(Kind::Environment, &path, None)?);
        }
        Ok(sorted(&self.entries, found))
    }

    /// Only files directly in `datasets/` are datasets; subfolders hold data files.
    fn datasets(&mut self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        for path in list(&self.root.join(DATASETS))?.files {
            found.push(self.file(Kind::Dataset, &path, None)?);
        }
        Ok(sorted(&self.entries, found))
    }

    fn mocks(&mut self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        for dir in list(&self.root.join(MOCKS))?.dirs {
            // `mocks/_lib` holds code shared by several mocks; it is not a mock.
            if dir
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('_'))
            {
                continue;
            }
            found.push(self.file(Kind::Mock, &dir.join(MOCK_FILE), None)?);
        }
        Ok(sorted(&self.entries, found))
    }

    fn globals(&mut self) -> Result<(), StoreError> {
        let path = self.root.join(GLOBALS).with_extension(EXTENSION);
        let id = self.file(Kind::Environment, &path, None)?;
        if let Some(mut entry) = self.entries.remove(&id) {
            entry.id = GLOBALS.to_owned();
            self.entries.insert(entry.id.clone(), entry);
        }
        Ok(())
    }

    /// Reads a file, or reuses what was read if it has not changed. Returns the item's ID. `place`
    /// is the kind inferred from where the file sits, as in [`disk::decode`].
    fn file(
        &mut self,
        place: Kind,
        path: &Path,
        parent: Option<&str>,
    ) -> Result<String, StoreError> {
        let stamp = stamp(place, path);
        // A file carrying an ID derived from its path may be doing so because of a duplicate ID, so
        // read it again to let it take back its own ID once the duplicate is gone.
        let known = self.old.get(path).filter(|old| {
            fits(place, old.kind)
                && old.stamp == stamp
                && stamp.is_some()
                && !(may_be_path_id(&old.id) && old.id == self.id_from(path))
        });
        let mut entry = match known {
            Some(old) => Entry::clone(old),
            None => read(place, path, stamp)?,
        };
        // A half-broken file, say with Git conflict markers, is still the same item, not a deleted
        // one.
        if let Some(old) = self.old.get(path).filter(|old| fits(place, old.kind)) {
            if entry.id.is_empty() {
                entry.id.clone_from(&old.id);
            }
            if entry.problem.is_some() {
                entry.order = old.order;
            }
        }
        // Two files with one ID means a file was copied by hand. The later file takes an ID from
        // its path, so every open gives the same ID.
        if entry.id.is_empty() || self.entries.contains_key(&entry.id) {
            entry.id = self.id_from(path);
        }
        entry.parent = parent.map(str::to_owned);
        entry.children = vec![];
        self.settle_examples(path, &mut entry.raw);
        self.settle_parts(path, &mut entry.raw);
        entry.doc = entry.raw.clone();
        entry.revision.clone_from(&entry.file);
        entry.lost_origin = false;
        let id = entry.id.clone();
        self.entries.insert(id.clone(), entry);
        Ok(id)
    }

    /// Examples are looked up by ID across the workspace. A hand-copied file has examples with the
    /// same IDs as the original, and left that way, editing an example of the copy would edit the
    /// original.
    fn settle_examples(&mut self, path: &Path, doc: &mut Arc<Doc>) {
        let Doc::Request(request) = doc.as_ref() else {
            return;
        };
        if !request.writes(LinkPart::Examples) {
            return;
        }
        if request.has_unclear_examples(&self.examples)
            && let Doc::Request(request) = Arc::make_mut(doc)
        {
            request.settle_examples(&self.examples, &relative(&self.root, path));
        }
        self.examples.extend(example_ids(doc).map(str::to_owned));
    }

    fn settle_parts(&self, path: &Path, doc: &mut Arc<Doc>) {
        if let Doc::Dataset(_) = doc.as_ref()
            && let Doc::Dataset(dataset) = Arc::make_mut(doc)
        {
            dataset.settle_ids(&relative(&self.root, path));
        }
    }

    fn id_from(&self, path: &Path) -> String {
        crate::id_from(&relative(&self.root, path))
    }
}

pub(super) fn relative<'a>(root: &Path, path: &'a Path) -> Cow<'a, str> {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy()
}

/// Reads a dataset file that is not in any workspace's `datasets/`.
pub fn dataset_file(path: &Path) -> Result<DatasetDoc, StoreError> {
    let text = fs::read_to_string(path).map_err(|source| StoreError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut doc = disk::dataset_in(&text).map_err(|problem| {
        StoreError::Refused(match problem.line {
            Some(line) => format!("line {line}: {}", problem.message),
            None => problem.message,
        })
    })?;
    // Any YAML file with a name reads as an empty dataset.
    if doc.extra.get("kind").and_then(|kind| kind.as_str()) != Some("dataset") {
        return Err(StoreError::Refused("not a dataset file".into()));
    }
    if let Some(problem) = doc.name_clash() {
        return Err(StoreError::Refused(problem));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    doc.settle_ids(&name);
    Ok(doc)
}

/// Writes a standalone dataset file. The file name stays, even when the dataset name changes.
pub fn write_dataset_file(path: &Path, id: &str, doc: &DatasetDoc) -> Result<(), StoreError> {
    let doc = Doc::Dataset(Box::new(doc.clone()));
    let mut text = disk::encode(id, 0, &doc)?;
    if path.exists() {
        text = comments::carry(&String::from_utf8_lossy(&disk::read(path)?), &text);
    }
    disk::write(path, &text)
}

/// IDs of the examples this very file holds.
fn example_ids(doc: &Doc) -> impl Iterator<Item = &str> {
    let own = match doc {
        Doc::Request(request) if request.writes(LinkPart::Examples) => &request.examples[..],
        _ => &[],
    };
    own.iter().map(|example| example.id.as_str())
}

/// Reads a single file not yet placed in the tree, so `id` is empty when the file records none.
pub(super) fn read_file(kind: Kind, path: &Path) -> Result<Entry, StoreError> {
    read(kind, path, stamp(kind, path))
}

/// A file sitting where `place` says may hold an item of kind `kind`.
fn fits(place: Kind, kind: Kind) -> bool {
    place == kind || (place.is_item() && kind.is_item())
}

/// A folder without a description file is still a folder, named after the directory.
fn read(place: Kind, path: &Path, stamp: Stamp) -> Result<Entry, StoreError> {
    let bytes = match stamp {
        Some(_) => disk::read(path)?,
        None => vec![],
    };
    let shown = if place.has_directory() {
        path.parent().and_then(Path::file_name)
    } else {
        path.file_stem()
    };
    let shown = shown.unwrap_or_default().to_string_lossy().into_owned();
    let (mut loaded, problem) = if bytes.is_empty() {
        (empty(place, shown), None)
    } else {
        match disk::decode(place, &bytes) {
            Ok(loaded) => (loaded, None),
            Err(problem) => {
                let mut loaded = empty(disk::readable_kind(place, &bytes), shown);
                loaded.id = disk::readable_id(&bytes);
                (loaded, Some(problem))
            }
        }
    };
    let file = match place {
        Kind::Mock => {
            if let Doc::Mock(mock) = &mut loaded.doc
                && let Some(home) = path.parent()
                && problem.is_none()
            {
                mock_files::fill(mock, home);
            }
            disk::revision(&mock_files::combined(path, bytes))
        }
        _ => disk::revision(&bytes),
    };
    let doc = Arc::new(loaded.doc);
    Ok(Entry {
        id: loaded.id.unwrap_or_default(),
        parent: None,
        kind: doc.kind(),
        path: path.to_owned(),
        order: loaded.order.unwrap_or(LAST),
        raw: doc.clone(),
        doc,
        revision: file.clone(),
        file,
        children: vec![],
        problem,
        lost_origin: false,
        stamp,
    })
}

fn empty(kind: Kind, name: String) -> Loaded {
    let doc = match kind {
        Kind::Collection => Doc::Collection(CollectionDoc {
            name,
            ..CollectionDoc::default()
        }),
        Kind::Folder => Doc::Folder(FolderDoc {
            name,
            ..FolderDoc::default()
        }),
        Kind::Request => Doc::Request(Box::new(RequestDoc {
            name,
            ..RequestDoc::default()
        })),
        Kind::Environment => Doc::Environment(EnvironmentDoc {
            name,
            ..EnvironmentDoc::default()
        }),
        Kind::Dataset => Doc::Dataset(Box::new(DatasetDoc {
            name,
            ..DatasetDoc::default()
        })),
        Kind::WebSocket => Doc::WebSocket(Box::new(WebSocketDoc {
            name,
            ..WebSocketDoc::default()
        })),
        Kind::Grpc => Doc::Grpc(Box::new(GrpcDoc {
            name,
            ..GrpcDoc::default()
        })),
        Kind::Mock => Doc::Mock(Box::new(MockDoc {
            name,
            ..MockDoc::default()
        })),
    };
    Loaded {
        id: None,
        order: None,
        doc,
    }
}

fn stamp(place: Kind, path: &Path) -> Stamp {
    if place == Kind::Mock {
        return mock_files::stamp(path);
    }
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

#[derive(Default)]
pub(super) struct Listing {
    pub(super) dirs: Vec<PathBuf>,
    /// Only `.yaml` files.
    pub(super) files: Vec<PathBuf>,
}

/// A folder that does not exist counts as empty. Hidden files and symlinks are skipped, since
/// symlinks can loop back.
pub(super) fn list(dir: &Path) -> Result<Listing, StoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Listing::default()),
        Err(error) => return Err(disk::at(dir)(error)),
    };
    let mut listing = Listing::default();
    let mut seen = HashSet::new();
    for entry in entries {
        let entry = entry.map_err(disk::at(dir))?;
        let kind = entry.file_type().map_err(disk::at(dir))?;
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        let path = entry.path();
        if hidden || !seen.insert(path.clone()) {
            continue;
        }
        if kind.is_dir() {
            listing.dirs.push(path);
        } else if kind.is_file() && path.extension().is_some_and(|end| end == EXTENSION) {
            listing.files.push(path);
        }
    }
    listing.dirs.sort();
    // With two files sharing an ID, the one read first keeps it. A copy has a longer name than the
    // original ("x 2", "x copy"), so compare names without extensions: with them, "x 2.yaml" would
    // come before "x.yaml".
    listing
        .files
        .sort_by_cached_key(|path| path.file_stem().map(std::ffi::OsStr::to_owned));
    Ok(listing)
}
