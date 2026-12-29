//! A workspace on disk as a snapshot. The app, the command line and the simulation all read and
//! write through here.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use apivo_store::{
    Content, Entry, MONITOR_KIND, Manifest, Removed, StoreError, Workspace, id_from, manifest_in,
};
use apivo_wire::Place;
use serde_json::Value;

use crate::{
    GLOBALS, MANIFEST, Node, Snapshot,
    beside::{self, Beside, FILE},
    state::WORKSPACE,
};

/// Two writes close together can share a modification time, so a file changed within this window is
/// always read again.
const FRESH: Duration = Duration::from_secs(2);

/// Modification time, length and content of a file at the previous read.
type Cached = (SystemTime, u64, Arc<Content>);

#[derive(Default)]
pub struct Tracked {
    /// Where each item was the last time it could be read, from the workspace root. A broken file
    /// no longer tells its ID.
    paths: HashMap<PathBuf, String>,
    /// The ID used in the store for files whose real ID differs.
    aliases: HashMap<String, String>,
    cache: HashMap<PathBuf, Cached>,
    /// Content at snapshot time, by store ID, so that something just edited from outside is not
    /// overwritten. Shared with `cache`: one more deep copy of ten thousand items shows on the
    /// clock.
    seen: HashMap<String, Arc<Content>>,
    unsure: bool,
}

fn relative(ws: &Workspace, path: &Path) -> PathBuf {
    path.strip_prefix(ws.root()).unwrap_or(path).to_owned()
}

/// Every field of the manifest except the format number and the ID, which belong to each machine.
fn manifest_node(manifest: &Manifest) -> Node {
    let mut content = Content::from_iter([("kind".to_owned(), WORKSPACE.into())]);
    if let Ok(Value::Object(mut fields)) = serde_json::to_value(manifest) {
        fields.shift_remove("apivo");
        fields.shift_remove("s1post");
        fields.shift_remove("id");
        content.extend(fields);
    }
    top_node(WORKSPACE, Some(content))
}

/// `None` when the content is not that of a manifest.
fn manifest_of(content: &Content, id: &str) -> Option<Manifest> {
    let mut fields = content.clone();
    fields.shift_remove("kind");
    // Each machine stamps its own format when writing.
    fields.shift_remove("apivo");
    fields.shift_remove("s1post");
    fields.insert("id".into(), id.into());
    serde_json::from_value(fields.into()).ok()
}

pub(crate) fn is_manifest(content: &Content) -> bool {
    manifest_of(content, "").is_some()
}

fn put_manifest(ws: &mut Workspace, content: &Content) -> Result<(), StoreError> {
    // A file was just edited from outside: take a new snapshot before writing.
    if ws.reload_manifest()? {
        return Err(StoreError::Conflict {
            id: MANIFEST.into(),
        });
    }
    let id = ws.manifest().id.clone();
    let manifest = manifest_of(content, &id).ok_or_else(|| {
        StoreError::Refused(
            "the workspace name and description from the server cannot be read".into(),
        )
    })?;
    ws.set_manifest(manifest)
}

/// An item at the outermost level, without an order. Empty content means the file cannot be read.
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

    /// Path of each item at the most recent successful read.
    pub fn paths(&self) -> &HashMap<PathBuf, String> {
        &self.paths
    }

    /// There is a broken file whose item is unknown.
    pub fn unsure(&self) -> bool {
        self.unsure
    }

    /// The ID the store is using for this item.
    pub fn store_id<'a>(&'a self, id: &'a str) -> &'a str {
        self.aliases.get(id).map_or(id, String::as_str)
    }

    /// Reads from disk again. Files that did not change are not reread.
    pub fn snapshot(&mut self, ws: &mut Workspace) -> Result<Snapshot, StoreError> {
        ws.reload()?;
        ws.reload_manifest()?;
        ws.write_missing_ids()?;
        self.look(ws)
    }

    /// Like [`Tracked::snapshot`] on the current tree, writing nothing to any file.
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
                    // The number for a file without a recorded order, kept below the limit where
                    // JSON stays exact.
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

    /// Something on disk is in the way of this item, last seen at `at`.
    pub fn is_blocked(ws: &Workspace, content: &Content, at: Option<&Path>) -> bool {
        beside::is_blocked(ws, content) || beside::is_behind_link(ws, content, at)
    }

    /// The item, or a file it carries, looks missing only because a symlink stands in its place.
    pub fn is_behind_link(ws: &Workspace, content: &Content, at: Option<&Path>) -> bool {
        beside::is_behind_link(ws, content, at)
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

    /// The content of one file, reread only when it has changed.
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
                        // When not even the ID line can be read, there is no telling which monitor
                        // it is.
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
            // Of two files differing only in letter case, one travels and the other stays on this
            // machine.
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

    /// Writes one item. Returns the file written.
    pub fn put(
        &mut self,
        ws: &mut Workspace,
        id: &str,
        node: &Node,
    ) -> Result<PathBuf, StoreError> {
        if id == MANIFEST {
            put_manifest(ws, &node.content)?;
            return Ok(ws.root().join(manifest_in(ws.root())));
        }
        let own = self.store_id(id).to_owned();
        // Read the file again right before overwriting: external editors know nothing about the
        // app's lock.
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
        // A file that exists now but was not seen at snapshot time: take a new snapshot before
        // merging.
        if !self.seen.contains_key(id) && ws.shared_file(path)?.is_file() {
            return Err(StoreError::Conflict { id: id.to_owned() });
        }
        ws.write_shared(path, &bytes)
    }

    /// Things outside the tree that the last snapshot saw.
    pub fn beside(&self, own: &str) -> Option<Beside> {
        let seen = self.seen.get(own)?;
        match seen.get("kind")?.as_str()? {
            MONITOR_KIND => Some(Beside::Monitor),
            FILE => Some(Beside::File(beside::file_path(seen)?.to_owned())),
            _ => None,
        }
    }

    /// Moves the item and everything inside into `trash`. `None` when it already went with its
    /// parent folder, or is the globals, which have no place in the trash.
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
        let kept = trash.join(apivo_store::new_id()).join("globals.yaml");
        let moved = kept
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::rename(&path, &kept));
        moved.map_err(|source| StoreError::Io { path, source })?;
        ws.reload()?;
        Ok(None)
    }

    /// External editors know nothing about the app's lock, so read the file again right before
    /// overwriting or putting it away. Differing from the snapshot is `Conflict`.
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

    /// Remembers where each item is, so that a broken file can still be identified.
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
