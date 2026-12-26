//! Đọc cả thư mục thành cây.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use super::{
    COLLECTIONS, Change, ENVIRONMENTS, Entry, FORMAT, GLOBALS, MANIFEST, Manifest, StoreError,
    Workspace,
    disk::{self, Loaded},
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
        let manifest = Self::read_manifest(&root)?;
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

    /// Chỉ đọc `s1post.yaml`, để biết tên và màu mà không phải đọc cả workspace.
    pub fn read_manifest(root: &Path) -> Result<Manifest, StoreError> {
        let path = root.join(MANIFEST);
        let bytes = disk::read(&path)?;
        let text = String::from_utf8_lossy(&bytes);
        let manifest: Manifest = disk::parse(&text).map_err(|problem| {
            StoreError::Broken(format!("{}: {}", path.display(), problem.message))
        })?;
        if manifest.s1post > FORMAT {
            return Err(StoreError::Newer(manifest.s1post));
        }
        Ok(manifest)
    }

    /// Đọc lại `s1post.yaml`, ví dụ sau khi Git kéo bản mới về. `true` khi nó khác bản đang giữ.
    pub fn reload_manifest(&mut self) -> Result<bool, StoreError> {
        let manifest = Self::read_manifest(&self.root)?;
        let changed = manifest != self.manifest;
        self.manifest = manifest;
        Ok(changed)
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
        let entries = scan.entries;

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

    /// Nhận một phần tử vừa được đặt ở `home`, chỉ đọc đúng chỗ đó. Đọc lại cả workspace sau mỗi lần
    /// thêm thì nhập vài trăm collection mất hàng phút.
    pub(super) fn graft(
        &mut self,
        kind: Kind,
        home: &Path,
        parent: Option<&str>,
    ) -> Result<String, StoreError> {
        let mut scan = Scan {
            root: self.root.clone(),
            old: HashMap::new(),
            entries: HashMap::new(),
        };
        let id = match kind {
            Kind::Collection | Kind::Folder => scan.group(kind, home, parent)?,
            Kind::Request | Kind::Environment => scan.file(kind, home, parent)?,
        };
        let found = scan.entries;
        // File nào giữ ID khi hai file trùng nhau thì chỉ lần đọc cả workspace mới biết.
        if found.keys().any(|id| self.entries.contains_key(id)) {
            self.reload()?;
            let entry = self.entries.values().find(|entry| entry.home() == home);
            return Ok(entry.ok_or(StoreError::NotFound(id))?.id.clone());
        }
        let mut change = Change {
            added: found.keys().cloned().collect(),
            moved: true,
            ..Change::default()
        };
        change.added.sort();
        self.entries.extend(found);
        let mut siblings = self.siblings(parent, kind).to_vec();
        siblings.push(id.clone());
        self.arrange(parent, kind, siblings);
        self.unseen.add(&change);
        Ok(id)
    }

    /// Bỏ khỏi cây một phần tử vừa rời khỏi đĩa, cùng mọi thứ bên trong.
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

    /// Đọc lại file của một phần tử vừa được đổi thứ tự.
    pub(super) fn reread(&mut self, id: &str) -> Result<(), StoreError> {
        let old = self.get(id)?.clone();
        let entry = Entry {
            id: old.id,
            parent: old.parent.clone(),
            children: old.children,
            ..read(old.kind, &old.path, stamp(&old.path))?
        };
        self.entries.insert(id.to_owned(), entry);
        let siblings = self.siblings(old.parent.as_deref(), old.kind).to_vec();
        self.arrange(old.parent.as_deref(), old.kind, siblings);
        Ok(())
    }

    fn arrange(&mut self, parent: Option<&str>, kind: Kind, ids: Vec<String>) {
        let ids = sorted(&self.entries, ids);
        match parent {
            Some(id) => {
                if let Some(entry) = self.entries.get_mut(id) {
                    entry.children = ids;
                }
            }
            None if kind == Kind::Environment => self.environments = ids,
            None => self.collections = ids,
        }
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
        // File đang hỏng dở, chẳng hạn còn dấu xung đột của Git, vẫn là phần tử cũ chứ không phải
        // một phần tử đã bị xóa.
        if entry.id.is_empty()
            && let Some(old) = self.old.get(path).filter(|old| old.kind == kind)
        {
            entry.id.clone_from(&old.id);
            if entry.problem.is_some() {
                entry.order = old.order;
            }
        }
        // Hai file trùng ID là do chép tay một file. File đứng sau nhận ID theo đường dẫn, để lần
        // mở nào cũng ra cùng một ID.
        if entry.id.is_empty() || self.entries.contains_key(&entry.id) {
            entry.id = self.id_from(path);
        }
        entry.parent = parent.map(str::to_owned);
        entry.children = vec![];
        let id = entry.id.clone();
        self.entries.insert(id.clone(), entry);
        Ok(id)
    }

    fn id_from(&self, path: &Path) -> String {
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        crate::id_from(&relative.to_string_lossy())
    }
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
    Ok(Entry {
        id: loaded.id.unwrap_or_default(),
        parent: None,
        kind,
        path: path.to_owned(),
        order: loaded.order.unwrap_or(LAST),
        doc: Arc::new(loaded.doc),
        revision: disk::revision(&bytes),
        children: vec![],
        problem,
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
