//! Đọc cả thư mục thành cây.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use super::{
    COLLECTIONS, Change, DATASETS, ENVIRONMENTS, Entry, FORMAT, GLOBALS, MANIFEST, MOCKS, Manifest,
    Removed, StoreError, Workspace, comments,
    disk::{self, Loaded},
    link, mock_files,
    monitor::read_monitors,
    naming::{COLLECTION_FILE, EXTENSION, FOLDER_FILE, MOCK_FILE},
};
use crate::{
    CollectionDoc, DatasetDoc, Doc, EnvironmentDoc, FolderDoc, GrpcDoc, Kind, LinkPart, MockDoc,
    RequestDoc, WebSocketDoc, tree::may_be_path_id,
};

/// File không ghi thứ tự thì đứng sau những file có ghi.
const LAST: i64 = i64::MAX;

/// Lúc sửa và độ dài của file, để lần đọc sau bỏ qua những file không đổi.
/// Với mock, số thứ hai là băm của độ dài và lúc sửa mọi file trong thư mục.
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

    /// Xem một phần tử trong thùng rác như một workspace chỉ có nó, mà không đưa nó về.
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

    /// Nhận những phần tử vừa được đặt ở `homes`, chỉ đọc đúng những chỗ đó. Đọc lại cả workspace
    /// sau mỗi lần thêm thì nhập vài trăm collection mất hàng phút.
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

    /// Những phần tử vừa đọc có dính tới phần tử đang có không. File nào giữ ID khi hai file trùng
    /// nhau, và bản liên kết nào đổi theo, thì chỉ lần đọc cả workspace mới biết.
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

/// Trùng thứ tự thì xếp theo ID, không theo đường dẫn: tên file khác nhau giữa các máy.
pub(super) fn sorted(entries: &HashMap<String, Entry>, mut ids: Vec<String>) -> Vec<String> {
    ids.sort_by(|a, b| (entries[a].order, a).cmp(&(entries[b].order, b)));
    ids
}

struct Scan<'a> {
    root: PathBuf,
    old: HashMap<PathBuf, &'a Entry>,
    entries: HashMap<String, Entry>,
    /// ID của những ví dụ đã đọc.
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

    /// Đọc một phần tử theo chỗ của nó trên đĩa: thư mục riêng, hoặc chính file của nó.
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

    /// Chỉ file nằm ngay trong `datasets/` là dataset; thư mục con chứa file dữ liệu.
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
            // `mocks/_lib` giữ code dùng chung cho nhiều mock, không phải một mock.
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

    /// Đọc một file, hoặc dùng lại bản đã đọc nếu file chưa đổi. Trả về ID của phần tử. `place` là
    /// loại suy ra từ chỗ đặt file, như ở [`disk::decode`].
    fn file(
        &mut self,
        place: Kind,
        path: &Path,
        parent: Option<&str>,
    ) -> Result<String, StoreError> {
        let stamp = stamp(place, path);
        // File đang mang ID suy từ đường dẫn có thể là vì trùng ID với file khác, nên đọc lại để nó
        // lấy lại ID của mình khi hết trùng.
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
        // File đang hỏng dở, chẳng hạn còn dấu xung đột của Git, vẫn là phần tử cũ chứ không phải
        // một phần tử đã bị xóa.
        if entry.id.is_empty()
            && let Some(old) = self.old.get(path).filter(|old| fits(place, old.kind))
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
        self.settle_examples(path, &mut entry.raw);
        self.settle_parts(path, &mut entry.raw);
        entry.doc = entry.raw.clone();
        entry.revision.clone_from(&entry.file);
        entry.lost_origin = false;
        let id = entry.id.clone();
        self.entries.insert(id.clone(), entry);
        Ok(id)
    }

    /// Ví dụ được tìm theo ID trong cả workspace. File chép tay có những ví dụ trùng ID với file gốc,
    /// để vậy thì sửa ví dụ của bản chép lại thành sửa bản gốc.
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

/// Đọc một file dataset không nằm trong `datasets/` của workspace nào.
pub fn dataset_file(path: &Path) -> Result<DatasetDoc, StoreError> {
    let text = fs::read_to_string(path).map_err(|source| StoreError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut doc = disk::dataset_in(&text).map_err(|problem| {
        StoreError::Refused(match problem.line {
            Some(line) => format!("dòng {line}: {}", problem.message),
            None => problem.message,
        })
    })?;
    // Mọi file YAML có tên đều đọc được thành dataset rỗng.
    if doc.extra.get("kind").and_then(|kind| kind.as_str()) != Some("dataset") {
        return Err(StoreError::Refused("không phải file dataset".into()));
    }
    if let Some(problem) = doc.name_clash() {
        return Err(StoreError::Refused(problem));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    doc.settle_ids(&name);
    Ok(doc)
}

/// Ghi một file dataset đứng riêng. Tên file giữ nguyên, kể cả khi tên dataset đổi.
pub fn write_dataset_file(path: &Path, id: &str, doc: &DatasetDoc) -> Result<(), StoreError> {
    let doc = Doc::Dataset(Box::new(doc.clone()));
    let mut text = disk::encode(id, 0, &doc)?;
    if path.exists() {
        text = comments::carry(&String::from_utf8_lossy(&disk::read(path)?), &text);
    }
    disk::write(path, &text)
}

/// ID của những ví dụ mà chính file này giữ.
fn example_ids(doc: &Doc) -> impl Iterator<Item = &str> {
    let own = match doc {
        Doc::Request(request) if request.writes(LinkPart::Examples) => &request.examples[..],
        _ => &[],
    };
    own.iter().map(|example| example.id.as_str())
}

/// Đọc riêng một file, chưa đặt vào cây nên `id` trống khi file không ghi ID.
pub(super) fn read_file(kind: Kind, path: &Path) -> Result<Entry, StoreError> {
    read(kind, path, stamp(kind, path))
}

/// File nằm ở chỗ của `place` có thể đang giữ phần tử loại `kind`.
fn fits(place: Kind, kind: Kind) -> bool {
    place == kind || (place.is_item() && kind.is_item())
}

/// Thư mục không có file mô tả vẫn là một folder, mang tên của thư mục.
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
                let kind = disk::readable_kind(place, &bytes);
                (empty(kind, shown), Some(problem))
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
    /// Chỉ các file `.yaml`.
    pub(super) files: Vec<PathBuf>,
}

/// Thư mục chưa có thì coi như trống. Bỏ qua file ẩn và symlink, vì symlink có thể trỏ vòng lại.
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
    // Hai file trùng ID thì file đọc trước được giữ. Bản chép mang tên dài hơn bản gốc ("x 2",
    // "x copy"), nên so tên không kèm đuôi: tính cả đuôi thì "x 2.yaml" đứng trước "x.yaml".
    listing
        .files
        .sort_by_cached_key(|path| path.file_stem().map(std::ffi::OsStr::to_owned));
    Ok(listing)
}
