//! Workspace trên đĩa dưới dạng bản chụp. App, dòng lệnh và bài mô phỏng đọc ghi qua đúng chỗ này.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use s1post_store::{
    Content, Entry, MONITOR_KIND, Manifest, Removed, StoreError, Workspace, id_from,
};
use s1post_wire::Place;
use serde_json::Value;

use crate::{
    GLOBALS, MANIFEST, Node, Snapshot,
    beside::{self, Beside, FILE},
};

/// Hai lần ghi liền nhau có thể cùng giờ sửa, nên file vừa sửa trong khoảng này luôn đọc lại.
const FRESH: Duration = Duration::from_secs(2);
/// Loại của phần tử giữ tên và mô tả workspace.
const WORKSPACE: &str = "workspace";

/// Lúc sửa, độ dài và nội dung của file ở lần đọc trước.
type Cached = (SystemTime, u64, Arc<Content>);

#[derive(Default)]
pub struct Tracked {
    /// Lần cuối đọc được thì phần tử nào nằm ở đâu, tính từ gốc workspace. File hỏng không còn cho
    /// biết ID của nó.
    paths: HashMap<PathBuf, String>,
    /// ID trong store của những file mà ID thật khác đi.
    aliases: HashMap<String, String>,
    cache: HashMap<PathBuf, Cached>,
    /// Nội dung lúc chụp, theo ID trong store, để không đè lên thứ vừa sửa từ ngoài. Dùng chung với
    /// `cache`: chép sâu mười nghìn phần tử thêm một lần là thấy được trên đồng hồ.
    seen: HashMap<String, Arc<Content>>,
    unsure: bool,
}

fn relative(ws: &Workspace, path: &Path) -> PathBuf {
    path.strip_prefix(ws.root()).unwrap_or(path).to_owned()
}

/// Mọi trường của `s1post.yaml` trừ số định dạng và ID, vốn là của riêng từng máy.
fn manifest_node(manifest: &Manifest) -> Node {
    let mut content = Content::from_iter([("kind".to_owned(), WORKSPACE.into())]);
    if let Ok(Value::Object(mut fields)) = serde_json::to_value(manifest) {
        fields.shift_remove("s1post");
        fields.shift_remove("id");
        content.extend(fields);
    }
    top_node(WORKSPACE, Some(content))
}

fn put_manifest(ws: &mut Workspace, content: &Content) -> Result<(), StoreError> {
    // File vừa bị sửa từ ngoài thì chụp lại rồi mới ghi.
    if ws.reload_manifest()? {
        return Err(StoreError::Conflict {
            id: MANIFEST.into(),
        });
    }
    let mut fields = content.clone();
    fields.shift_remove("kind");
    fields.insert("s1post".into(), ws.manifest().s1post.into());
    fields.insert("id".into(), ws.manifest().id.clone().into());
    let manifest = serde_json::from_value(fields.into()).map_err(|_| {
        StoreError::Refused(
            "the workspace name and description from the server cannot be read".into(),
        )
    })?;
    ws.set_manifest(manifest)
}

/// Phần tử đứng ở cấp ngoài cùng, không có thứ tự. Nội dung trống là file không đọc được.
fn top_node(kind: &str, content: Option<Content>) -> Node {
    Node {
        kind: kind.into(),
        place: Place {
            parent: None,
            order: 0,
        },
        broken: content.is_none(),
        content: content.unwrap_or_default(),
    }
}

impl Tracked {
    pub fn new(paths: HashMap<PathBuf, String>) -> Self {
        Self {
            paths,
            ..Self::default()
        }
    }

    /// Đường dẫn của từng phần tử ở lần đọc được gần nhất.
    pub fn paths(&self) -> &HashMap<PathBuf, String> {
        &self.paths
    }

    /// Có file hỏng mà không biết là phần tử nào.
    pub fn unsure(&self) -> bool {
        self.unsure
    }

    /// ID mà store đang dùng cho phần tử này.
    pub fn store_id<'a>(&'a self, id: &'a str) -> &'a str {
        self.aliases.get(id).map_or(id, String::as_str)
    }

    /// Đọc lại từ đĩa. Không đổi gì thì không đọc lại file nào.
    pub fn snapshot(&mut self, ws: &mut Workspace) -> Result<Snapshot, StoreError> {
        ws.reload()?;
        ws.reload_manifest()?;
        ws.write_missing_ids()?;
        self.look(ws)
    }

    /// Như [`Tracked::snapshot`] trên cây đang có, và không ghi gì vào file nào.
    pub fn look(&mut self, ws: &Workspace) -> Result<Snapshot, StoreError> {
        self.aliases.clear();
        self.seen.clear();
        self.unsure = false;
        let mut names: HashMap<&str, String> = HashMap::new();
        for entry in ws.entries() {
            if entry.problem.is_none() {
                continue;
            }
            match self.paths.get(&relative(ws, &entry.path)) {
                Some(real) if *real != entry.id && ws.get(real).is_err() => {
                    names.insert(&entry.id, real.clone());
                    self.aliases.insert(real.clone(), entry.id.clone());
                }
                Some(_) => {}
                None => self.unsure = true,
            }
        }
        let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_owned());
        let mut snapshot = Snapshot::new();
        snapshot.insert(MANIFEST.to_owned(), manifest_node(ws.manifest()));
        let mut kept = HashMap::new();
        for entry in ws.entries() {
            if entry.id == GLOBALS && !entry.path.exists() {
                continue;
            }
            let content = self.content(ws, entry, &mut kept)?;
            if let Some(content) = &content {
                self.seen.insert(entry.id.clone(), content.clone());
            }
            let content = content.map(|content| (*content).clone());
            let kind = serde_json::to_value(entry.kind).unwrap_or_default();
            let node = Node {
                kind: kind.as_str().unwrap_or_default().to_owned(),
                place: Place {
                    parent: entry.parent.as_deref().map(name),
                    // Số của file chưa ghi thứ tự, giữ dưới mức JSON còn chính xác.
                    order: entry.order.min(1 << 52),
                },
                broken: content.is_none(),
                content: content.unwrap_or_default(),
            };
            snapshot.insert(name(&entry.id), node);
        }
        self.monitors(ws, &mut snapshot);
        self.shared(ws, &mut snapshot, &mut kept)?;
        self.cache = kept;
        Ok(snapshot)
    }

    fn content(
        &mut self,
        ws: &Workspace,
        entry: &Entry,
        kept: &mut HashMap<PathBuf, Cached>,
    ) -> Result<Option<Arc<Content>>, StoreError> {
        if entry.problem.is_some() {
            return Ok(None);
        }
        self.remembered(&entry.path, entry.stamp(), kept, || {
            Ok(ws.raw(&entry.id)?.content)
        })
    }

    /// Nội dung của một file, chỉ đọc lại khi nó đã đổi.
    fn remembered(
        &mut self,
        path: &Path,
        stamp: Option<(SystemTime, u64)>,
        kept: &mut HashMap<PathBuf, Cached>,
        read: impl FnOnce() -> Result<Option<Content>, StoreError>,
    ) -> Result<Option<Arc<Content>>, StoreError> {
        if let Some((modified, size)) = stamp
            && modified.elapsed().is_ok_and(|age| age > FRESH)
            && let Some(cached) = self.cache.remove(path)
            && (cached.0, cached.1) == (modified, size)
        {
            let content = cached.2.clone();
            kept.insert(path.to_owned(), cached);
            return Ok(Some(content));
        }
        let content = read()?.map(Arc::new);
        if let (Some((modified, size)), Some(content)) = (stamp, &content) {
            kept.insert(path.to_owned(), (modified, size, content.clone()));
        }
        Ok(content)
    }

    fn monitors(&mut self, ws: &Workspace, snapshot: &mut Snapshot) {
        for entry in ws.monitors() {
            let at = relative(ws, &entry.path);
            let id = entry.id.clone();
            let content = ws.raw_monitor(&id).ok().flatten();
            let id = match &content {
                Some(content) => {
                    self.seen.insert(id.clone(), Arc::new(content.clone()));
                    id
                }
                None => match self.paths.get(&at) {
                    Some(real) => {
                        self.aliases.insert(real.clone(), id);
                        real.clone()
                    }
                    None => {
                        // Không đọc được cả dòng ID thì không biết đó là monitor nào.
                        self.unsure |= id == id_from(&at.to_string_lossy());
                        id
                    }
                },
            };
            snapshot.insert(id, top_node(MONITOR_KIND, content));
        }
    }

    fn shared(
        &mut self,
        ws: &Workspace,
        snapshot: &mut Snapshot,
        kept: &mut HashMap<PathBuf, Cached>,
    ) -> Result<(), StoreError> {
        for path in ws.shared_files()? {
            let id = beside::file_id(&path);
            // Hai file chỉ khác chữ hoa thường thì một file đi, file kia ở lại máy.
            if snapshot.contains_key(&id) {
                continue;
            }
            let on_disk = ws.root().join(&path);
            let content = self.remembered(&on_disk, beside::stamp(&on_disk), kept, || {
                Ok(beside::read_file(&path, &on_disk))
            })?;
            if let Some(content) = &content {
                self.seen.insert(id.clone(), content.clone());
            }
            let content = content.map(Arc::unwrap_or_clone);
            snapshot.insert(id, top_node(FILE, content));
        }
        Ok(())
    }

    /// Ghi một phần tử. Trả về file vừa ghi.
    pub fn put(
        &mut self,
        ws: &mut Workspace,
        id: &str,
        node: &Node,
    ) -> Result<PathBuf, StoreError> {
        if id == MANIFEST {
            put_manifest(ws, &node.content)?;
            return Ok(ws.root().join("s1post.yaml"));
        }
        let own = self.store_id(id).to_owned();
        // Đọc lại file ngay trước khi ghi đè: trình soạn thảo ngoài không biết tới khóa của app.
        self.untouched(ws, &own)?;
        if node.kind == MONITOR_KIND || node.kind == FILE {
            let path = self.put_beside(ws, &own, node)?;
            self.seen.remove(&own);
            self.paths.retain(|_, known| known != id);
            self.paths.insert(relative(ws, &path), id.to_owned());
            self.cache.remove(&path);
            return Ok(path);
        }
        let parent = node
            .place
            .parent
            .as_deref()
            .map(|id| self.store_id(id).to_owned());
        let content = (!node.broken).then_some(&node.content);
        let path = ws.put_raw(&own, parent.as_deref(), node.place.order, content)?;
        self.seen.remove(&own);
        self.paths.retain(|_, known| known != id);
        self.paths.insert(relative(ws, &path), id.to_owned());
        self.cache.remove(&path);
        Ok(path)
    }

    fn put_beside(
        &mut self,
        ws: &mut Workspace,
        id: &str,
        node: &Node,
    ) -> Result<PathBuf, StoreError> {
        if node.kind == MONITOR_KIND {
            return match node.broken {
                true => Ok(ws.monitor(id)?.path.clone()),
                false => ws.put_raw_monitor(id, &node.content),
            };
        }
        let path = beside::file_path(&node.content).filter(|path| beside::file_id(path) == id);
        let path =
            path.ok_or_else(|| StoreError::Refused("this file cannot be renamed here".into()))?;
        let bytes = beside::file_bytes(&node.content)
            .ok_or_else(|| StoreError::Refused(format!("could not read the contents of {path}")))?;
        // File vừa có ở đây mà lúc chụp chưa thấy thì chụp lại rồi mới ghép.
        if !self.seen.contains_key(id) && ws.shared_file(path)?.exists() {
            return Err(StoreError::Conflict { id: id.to_owned() });
        }
        ws.write_shared(path, &bytes)
    }

    /// Thứ nằm ngoài cây mà lần chụp gần nhất đã thấy.
    pub fn beside(&self, own: &str) -> Option<Beside> {
        let seen = self.seen.get(own)?;
        match seen.get("kind")?.as_str()? {
            MONITOR_KIND => Some(Beside::Monitor),
            FILE => Some(Beside::File(beside::file_path(seen)?.to_owned())),
            _ => None,
        }
    }

    /// Chuyển phần tử cùng mọi thứ bên trong vào `trash`. `None` khi nó đã đi cùng folder chứa nó,
    /// hay là biến toàn cục, thứ không có chỗ trong thùng rác.
    pub fn remove(
        &mut self,
        ws: &mut Workspace,
        id: &str,
        trash: &Path,
    ) -> Result<Option<Removed>, StoreError> {
        let own = self.store_id(id).to_owned();
        if let Some(beside) = self.beside(&own) {
            self.untouched(ws, &own)?;
            beside.discard(ws, &own, trash)?;
            return Ok(None);
        }
        if ws.get(&own).is_err() {
            return Ok(None);
        }
        self.untouched(ws, &own)?;
        if own != GLOBALS {
            return Ok(Some(ws.remove(&own, trash)?));
        }
        let path = ws.get(&own)?.path.clone();
        let kept = trash.join(s1post_store::new_id()).join("globals.yaml");
        let moved = kept
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::rename(&path, &kept));
        moved.map_err(|source| StoreError::Io { path, source })?;
        ws.reload()?;
        Ok(None)
    }

    /// Trình soạn thảo ngoài không biết tới khóa của app, nên đọc lại file ngay trước khi ghi đè hay
    /// cất nó. Khác với lúc chụp là `Conflict`.
    pub fn untouched(&self, ws: &Workspace, own: &str) -> Result<(), StoreError> {
        let Some(seen) = self.seen.get(own) else {
            return Ok(());
        };
        let now = match self.beside(own) {
            Some(beside) => beside.content(ws, own),
            None => ws.raw(own).ok().and_then(|raw| raw.content),
        };
        match now {
            Some(now) if now == **seen => Ok(()),
            _ => Err(StoreError::Conflict { id: own.to_owned() }),
        }
    }

    /// Nhớ lại phần tử nào đang nằm ở đâu, để khi file hỏng vẫn biết nó là ai.
    pub fn learn(&mut self, ws: &Workspace) {
        let items = (ws.entries()).map(|entry| (&entry.id, &entry.path, entry.problem.is_some()));
        let monitors =
            (ws.monitors().iter()).map(|entry| (&entry.id, &entry.path, entry.problem.is_some()));
        self.paths = items
            .chain(monitors)
            .filter_map(|(id, path, broken)| {
                let path = relative(ws, path);
                let id = match broken {
                    false => id.clone(),
                    true => self.paths.get(&path)?.clone(),
                };
                Some((path, id))
            })
            .collect();
    }
}
