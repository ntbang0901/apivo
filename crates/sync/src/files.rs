//! Workspace trên đĩa dưới dạng bản chụp. App, dòng lệnh và bài mô phỏng đọc ghi qua đúng chỗ này.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use s1post_store::{Content, Entry, Manifest, Removed, StoreError, Workspace};
use s1post_wire::Place;
use serde_json::Value;

use crate::{GLOBALS, MANIFEST, Node, Snapshot};

/// Hai lần ghi liền nhau có thể cùng giờ sửa, nên file vừa sửa trong khoảng này luôn đọc lại.
const FRESH: Duration = Duration::from_secs(2);
/// Loại của phần tử giữ tên và mô tả workspace.
const WORKSPACE: &str = "workspace";

#[derive(Default)]
pub struct Tracked {
    /// Lần cuối đọc được thì phần tử nào nằm ở đâu, tính từ gốc workspace. File hỏng không còn cho
    /// biết ID của nó.
    paths: HashMap<PathBuf, String>,
    /// ID trong store của những file mà ID thật khác đi.
    aliases: HashMap<String, String>,
    cache: HashMap<PathBuf, (SystemTime, u64, Content)>,
    /// Nội dung lúc chụp, theo ID trong store, để không đè lên thứ vừa sửa từ ngoài.
    seen: HashMap<String, Content>,
    unsure: bool,
}

fn relative(ws: &Workspace, path: &Path) -> PathBuf {
    path.strip_prefix(ws.root()).unwrap_or(path).to_owned()
}

fn manifest_node(manifest: &Manifest) -> Node {
    let mut content = Content::from_iter([
        ("kind".to_owned(), WORKSPACE.into()),
        ("name".to_owned(), manifest.name.clone().into()),
    ]);
    if !manifest.description.is_empty() {
        content.insert("description".into(), manifest.description.clone().into());
    }
    content.extend(manifest.extra.clone());
    Node {
        kind: WORKSPACE.into(),
        place: Place {
            parent: None,
            order: 0,
        },
        content,
        broken: false,
    }
}

fn put_manifest(ws: &mut Workspace, content: &Content) -> Result<(), StoreError> {
    let mut extra = content.clone();
    extra.shift_remove("kind");
    let mut text = |key: &str| {
        let value = extra.shift_remove(key);
        value
            .as_ref()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let (name, description) = (text("name"), text("description"));
    ws.set_manifest(Manifest {
        name,
        description,
        extra,
        ..ws.manifest().clone()
    })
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
        self.cache = kept;
        Ok(snapshot)
    }

    fn content(
        &mut self,
        ws: &Workspace,
        entry: &Entry,
        kept: &mut HashMap<PathBuf, (SystemTime, u64, Content)>,
    ) -> Result<Option<Content>, StoreError> {
        if entry.problem.is_some() {
            return Ok(None);
        }
        let stamp = fs::metadata(&entry.path)
            .ok()
            .and_then(|meta| Some((meta.modified().ok()?, meta.len())));
        if let Some((modified, size)) = stamp
            && modified.elapsed().is_ok_and(|age| age > FRESH)
            && let Some(cached) = self.cache.remove(&entry.path)
            && (cached.0, cached.1) == (modified, size)
        {
            let content = cached.2.clone();
            kept.insert(entry.path.clone(), cached);
            return Ok(Some(content));
        }
        let content = ws.raw(&entry.id)?.content;
        if let (Some((modified, size)), Some(content)) = (stamp, &content) {
            kept.insert(entry.path.clone(), (modified, size, content.clone()));
        }
        Ok(content)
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
        let parent = node
            .place
            .parent
            .as_deref()
            .map(|id| self.store_id(id).to_owned());
        let content = (!node.broken).then_some(&node.content);
        let path = ws.put_raw(&own, parent.as_deref(), node.place.order, content)?;
        self.paths.retain(|_, known| known != id);
        self.paths.insert(relative(ws, &path), id.to_owned());
        self.cache.remove(&path);
        Ok(path)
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
        let changed = StoreError::Conflict { id: own.to_owned() };
        match ws.raw(own) {
            Ok(raw) if raw.content.as_ref() == Some(seen) => Ok(()),
            _ => Err(changed),
        }
    }

    /// Nhớ lại phần tử nào đang nằm ở đâu, để khi file hỏng vẫn biết nó là ai.
    pub fn learn(&mut self, ws: &Workspace) {
        self.paths = ws
            .entries()
            .filter_map(|entry| {
                let path = relative(ws, &entry.path);
                let id = match entry.problem {
                    None => entry.id.clone(),
                    Some(_) => self.paths.get(&path)?.clone(),
                };
                Some((path, id))
            })
            .collect();
    }
}
