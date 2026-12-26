//! Đọc cả thư mục thành cây.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use super::{
    COLLECTIONS, Change, ENVIRONMENTS, Entry, FORMAT, GLOBALS, MANIFEST, Manifest, Removed,
    StoreError, Workspace,
    disk::{self, Loaded},
    link,
    naming::{COLLECTION_FILE, EXTENSION, FOLDER_FILE},
};
use crate::{CollectionDoc, Doc, EnvironmentDoc, FolderDoc, Kind, RequestDoc};

/// File không ghi thứ tự thì đứng sau những file có ghi.
const LAST: i64 = i64::MAX;

/// Lúc sửa và độ dài của file, để lần đọc sau bỏ qua những file không đổi.
pub(super) type Stamp = Option<(SystemTime, u64)>;

impl Workspace {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let root = root.into();
        let path = root.join(MANIFEST);
        let bytes = disk::read(&path)?;
        let text = String::from_utf8_lossy(&bytes);
        let manifest: Manifest = disk::parse(&text).map_err(|problem| {
            StoreError::Broken(format!("{}: {}", path.display(), problem.message))
        })?;
        if manifest.s1post > FORMAT {
            return Err(StoreError::Newer(manifest.s1post));
        }
        let mut workspace = Self {
            root,
            manifest,
            entries: HashMap::new(),
            collections: vec![],
            environments: vec![],
            unseen: Change::default(),
        };
        workspace.reload()?;
        workspace.take_change();
        Ok(workspace)
    }

    /// Xem một phần tử trong thùng rác như một workspace chỉ có nó, mà không đưa nó về.
    pub fn peek(removed: &Removed) -> Result<Self, StoreError> {
        let root = removed.path.parent().unwrap_or(&removed.path).to_owned();
        let mut scan = Scan {
            root: root.clone(),
            old: HashMap::new(),
            entries: HashMap::new(),
        };
        let id = match removed.kind {
            Kind::Collection | Kind::Folder => scan.group(removed.kind, &removed.path, None)?,
            Kind::Request | Kind::Environment => scan.file(removed.kind, &removed.path, None)?,
        };
        let mut entries = scan.entries;
        link::join(&mut entries);
        let mut workspace = Self {
            root,
            manifest: Manifest::default(),
            entries,
            collections: vec![id],
            environments: vec![],
            unseen: Change::default(),
        };
        workspace.show_kept(link::Bonds::read(&removed.path));
        Ok(workspace)
    }

    /// Đọc lại những file đã đổi trên đĩa và cho biết cái gì khác trước.
    pub fn reload(&mut self) -> Result<Change, StoreError> {
        let mut scan = Scan {
            root: self.root.clone(),
            old: self
                .entries
                .values()
                .map(|entry| (entry.path.clone(), entry))
                .collect(),
            entries: HashMap::new(),
        };
        let collections = scan.collections()?;
        let environments = scan.environments()?;
        scan.globals()?;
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
        change.moved |= self.collections != collections || self.environments != environments;
        change.added.sort();
        change.changed.sort();
        change.removed.sort();
        self.entries = entries;
        self.collections = collections;
        self.environments = environments;
        self.unseen.add(&change);
        Ok(change)
    }
}

impl Workspace {
    /// Đưa vào cây những gì vừa được chuyển tới `home`, mà không đọc lại cả workspace. `None` là
    /// việc này có thể đụng tới phần tử khác, nên phải đọc lại hết mới đúng.
    pub(super) fn take_in(
        &mut self,
        kind: Kind,
        home: &Path,
        parent: Option<&str>,
    ) -> Result<Option<String>, StoreError> {
        let mut scan = Scan {
            root: self.root.clone(),
            old: HashMap::new(),
            entries: HashMap::new(),
        };
        let id = match kind {
            Kind::Collection | Kind::Folder => scan.group(kind, home, parent)?,
            Kind::Request | Kind::Environment => scan.file(kind, home, parent)?,
        };
        let mut fresh = scan.entries;
        let is_new = |id: &String| fresh.contains_key(id);
        let origin = |entry: &Entry| link::link_of(&entry.raw).map(|link| link.to.clone());
        let is_apart = fresh.keys().all(|id| !self.entries.contains_key(id))
            && fresh.values().filter_map(origin).all(|to| is_new(&to))
            && !self
                .entries
                .values()
                .filter_map(origin)
                .any(|to| is_new(&to));
        if !is_apart {
            return Ok(None);
        }
        link::join(&mut fresh);
        let mut added: Vec<String> = fresh.keys().cloned().collect();
        added.sort();
        self.entries.extend(fresh);
        let mut siblings = self.siblings(parent, kind).to_vec();
        siblings.push(id.clone());
        let siblings = sorted(&self.entries, siblings);
        match parent {
            Some(parent) => {
                if let Some(entry) = self.entries.get_mut(parent) {
                    entry.children = siblings;
                }
            }
            None if kind == Kind::Environment => self.environments = siblings,
            None => self.collections = siblings,
        }
        self.unseen.add(&Change {
            added,
            moved: true,
            ..Change::default()
        });
        Ok(Some(id))
    }
}

fn sorted(entries: &HashMap<String, Entry>, mut ids: Vec<String>) -> Vec<String> {
    ids.sort_by_key(|id| {
        let entry = &entries[id];
        (entry.order, entry.path.clone())
    });
    ids
}

struct Scan<'a> {
    root: PathBuf,
    old: HashMap<PathBuf, &'a Entry>,
    entries: HashMap<String, Entry>,
}

impl Scan<'_> {
    fn collections(&mut self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        for dir in list(&self.root.join(COLLECTIONS))?.dirs {
            found.push(self.group(Kind::Collection, &dir, None)?);
        }
        Ok(sorted(&self.entries, found))
    }

    /// Collection hoặc folder: một thư mục, mỗi file trong đó là một request.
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

    fn environments(&mut self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        for path in list(&self.root.join(ENVIRONMENTS))?.files {
            found.push(self.file(Kind::Environment, &path, None)?);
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

    /// Đọc một file, hoặc dùng lại bản đã đọc nếu file chưa đổi. Trả về ID của phần tử.
    fn file(
        &mut self,
        kind: Kind,
        path: &Path,
        parent: Option<&str>,
    ) -> Result<String, StoreError> {
        let stamp = stamp(path);
        let known = self
            .old
            .get(path)
            .filter(|old| old.kind == kind && old.stamp == stamp && stamp.is_some());
        let mut entry = match known {
            Some(old) => Entry::clone(old),
            None => read(kind, path, stamp)?,
        };
        // Hai file trùng ID là do chép tay một file. File đứng sau nhận ID theo đường dẫn, để lần
        // mở nào cũng ra cùng một ID.
        if entry.id.is_empty() || self.entries.contains_key(&entry.id) {
            entry.id = self.id_from(path);
        }
        entry.parent = parent.map(str::to_owned);
        entry.children = vec![];
        entry.doc = entry.raw.clone();
        entry.revision.clone_from(&entry.file);
        entry.lost_origin = false;
        let id = entry.id.clone();
        self.entries.insert(id.clone(), entry);
        Ok(id)
    }

    fn id_from(&self, path: &Path) -> String {
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        let name = relative.to_string_lossy();
        uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, name.as_bytes()).to_string()
    }
}

/// Đọc riêng một file, chưa đặt vào cây nên `id` trống khi file không ghi ID.
pub(super) fn read_file(kind: Kind, path: &Path) -> Result<Entry, StoreError> {
    read(kind, path, stamp(path))
}

/// Thư mục không có file mô tả vẫn là một folder, mang tên của thư mục.
fn read(kind: Kind, path: &Path, stamp: Stamp) -> Result<Entry, StoreError> {
    let bytes = match stamp {
        Some(_) => disk::read(path)?,
        None => vec![],
    };
    let shown = match kind {
        Kind::Collection | Kind::Folder => path.parent().and_then(Path::file_name),
        Kind::Request | Kind::Environment => path.file_stem(),
    };
    let shown = shown.unwrap_or_default().to_string_lossy().into_owned();
    let (loaded, problem) = if bytes.is_empty() {
        (empty(kind, shown), None)
    } else {
        match disk::decode(kind, &bytes) {
            Ok(loaded) => (loaded, None),
            Err(problem) => (empty(kind, shown), Some(problem)),
        }
    };
    let doc = Arc::new(loaded.doc);
    let file = disk::revision(&bytes);
    Ok(Entry {
        id: loaded.id.unwrap_or_default(),
        parent: None,
        kind,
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
    };
    Loaded {
        id: None,
        order: None,
        doc,
    }
}

fn stamp(path: &Path) -> Stamp {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

#[derive(Default)]
struct Listing {
    dirs: Vec<PathBuf>,
    /// Chỉ các file `.yaml`.
    files: Vec<PathBuf>,
}

/// Thư mục chưa có thì coi như trống. Bỏ qua file ẩn và symlink, vì symlink có thể trỏ vòng lại.
fn list(dir: &Path) -> Result<Listing, StoreError> {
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
    listing.files.sort();
    Ok(listing)
}
