//! A real user's machine: a folder of YAML managed by `s1post-store`, read and written through the
//! same code the app uses.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use s1post_store::{Content, Doc, Place as Spot, Tree, Workspace};
use s1post_sync::{Delta, Disk, GLOBALS, MANIFEST, Node, Snapshot, State, Tracked, Trouble};

use crate::mem::{Fuse, User, kind_of};

pub struct Files {
    root: PathBuf,
    trash: PathBuf,
    saved: PathBuf,
    ws: Workspace,
    tracked: Tracked,
    fuse: Fuse,
    hidden: HashMap<String, Vec<u8>>,
    /// Broken files that were put away, then the server's version came back and broke again.
    older: Vec<Vec<u8>>,
}

fn find(dir: &Path, mark: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    entries.map(|e| e.unwrap().path()).find_map(|path| {
        if path.is_dir() {
            return find(&path, mark);
        }
        fs::read_to_string(&path)
            .is_ok_and(|text| text.starts_with(mark))
            .then_some(path)
    })
}

fn everything(dir: &Path, text: &mut String) {
    for entry in fs::read_dir(dir).into_iter().flatten() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            everything(&path, text);
        } else {
            *text += &fs::read_to_string(&path).unwrap();
        }
    }
}

fn failed(error: impl std::fmt::Display) -> Trouble {
    Trouble::Failed(error.to_string())
}

fn doc(content: &Content) -> Doc {
    serde_json::from_value(serde_json::Value::Object(content.clone())).unwrap()
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Kept {
    state: State,
    paths: HashMap<PathBuf, String>,
}

impl Files {
    pub fn new(dir: &Path) -> Self {
        let root = dir.join("ws");
        fs::create_dir_all(dir).unwrap();
        let ws = Workspace::create(&root, "Thử").unwrap();
        Self {
            root,
            trash: dir.join("trash"),
            saved: dir.join("state.json"),
            ws,
            tracked: Tracked::default(),
            fuse: Fuse::default(),
            hidden: HashMap::new(),
            older: vec![],
        }
    }

    fn kept(&self) -> Kept {
        let text = fs::read(&self.saved);
        text.map_or_else(
            |_| Kept::default(),
            |text| serde_json::from_slice(&text).unwrap(),
        )
    }
}

impl Disk for Files {
    fn snapshot(&mut self) -> Result<Snapshot, Trouble> {
        self.fuse.alive()?;
        self.tracked.snapshot(&mut self.ws).map_err(failed)
    }
    fn put(&mut self, id: &str, node: &Node) -> Result<(), Trouble> {
        self.fuse.burn()?;
        self.tracked
            .put(&mut self.ws, id, node)
            .map(drop)
            .map_err(failed)
    }
    fn trash(&mut self, id: &str, aside: bool, _: &str) -> Result<(), Trouble> {
        self.fuse.burn()?;
        let trash = self.trash.join(if aside { "aside" } else { "synced" });
        self.tracked
            .remove(&mut self.ws, id, &trash)
            .map(drop)
            .map_err(failed)
    }
    fn is_blocked(&self, _: &str, content: &Content) -> bool {
        Tracked::is_blocked(&self.ws, content, None)
    }
    fn settle(&mut self) -> Result<(), Trouble> {
        self.fuse.alive()
    }
    /// Opens again from scratch, as if the app had just started.
    fn load(&mut self) -> Result<State, Trouble> {
        self.fuse.alive()?;
        self.ws = Workspace::open(&self.root).map_err(failed)?;
        let kept = self.kept();
        self.tracked = Tracked::new(kept.paths);
        Ok(kept.state)
    }
    fn commit(&mut self, change: &Delta) -> Result<(), Trouble> {
        self.fuse.alive()?;
        let mut kept = self.kept();
        change.apply_to(&mut kept.state);
        self.ws.reload().map_err(failed)?;
        self.tracked.learn(&self.ws);
        kept.paths.clone_from(self.tracked.paths());
        fs::write(&self.saved, serde_json::to_vec(&kept).unwrap()).map_err(failed)
    }
    fn unsure(&self) -> bool {
        self.tracked.unsure()
    }
}

impl User for Files {
    fn tree(&mut self) -> Snapshot {
        self.tracked.snapshot(&mut self.ws).unwrap()
    }
    fn create(&mut self, id: &str, parent: Option<&str>, index: usize, content: &Content) {
        if id == GLOBALS {
            self.ws.put_raw(id, None, 1, Some(content)).unwrap();
            return;
        }
        let tree = Tree {
            id: id.into(),
            doc: Arc::new(doc(content)),
            children: vec![],
        };
        let place = Spot {
            parent: parent.map(|parent| self.tracked.store_id(parent).to_owned()),
            index: Some(index),
        };
        assert_eq!(self.ws.insert(&tree, &place).unwrap(), id);
    }
    fn edit(&mut self, id: &str, content: &Content) {
        if id == MANIFEST {
            let node = Node {
                kind: kind_of(content).into(),
                content: content.clone(),
                ..crate::mem::manifest()
            };
            self.tracked.put(&mut self.ws, id, &node).unwrap();
            return;
        }
        let own = self.tracked.store_id(id).to_owned();
        let entry = self.ws.get(&own).unwrap();
        if serde_json::to_value(entry.kind).unwrap() == kind_of(content) {
            self.ws.save(&own, doc(content), None).unwrap();
            return;
        }
        let (parent, order) = (entry.parent.clone(), entry.order);
        self.ws
            .put_raw(&own, parent.as_deref(), order, Some(content))
            .unwrap();
    }
    fn relocate(&mut self, id: &str, parent: Option<&str>, index: usize) {
        let own = self.tracked.store_id(id).to_owned();
        let place = Spot {
            parent: parent.map(|parent| self.tracked.store_id(parent).to_owned()),
            index: Some(index),
        };
        self.ws.relocate(&[own], &place).unwrap();
    }
    fn remove(&mut self, id: &str) {
        let trash = self.trash.join("by-user");
        self.tracked.remove(&mut self.ws, id, &trash).unwrap();
    }
    fn spoil(&mut self, id: &str) {
        let own = self.tracked.store_id(id).to_owned();
        let path = self.ws.get(&own).unwrap().path.clone();
        self.older
            .extend(self.hidden.insert(id.into(), fs::read(&path).unwrap()));
        fs::write(&path, format!("# broken {id}\nurl: {{{{host}}}}/x\n  - [")).unwrap();
        self.ws.reload().unwrap();
    }
    fn repair(&mut self, id: &str) -> bool {
        let mark = format!("# broken {id}\n");
        let Some(good) = self.hidden.remove(id) else {
            return false;
        };
        let Some(path) = find(&self.root, &mark) else {
            assert!(
                find(&self.trash.join("synced"), &mark).is_none(),
                "sync threw away a broken file"
            );
            if find(&self.trash.join("aside"), &mark).is_some() {
                self.hidden.insert(id.into(), good);
            }
            return false;
        };
        fs::write(path, good).unwrap();
        self.ws.reload().unwrap();
        true
    }
    fn set_fuse(&mut self, writes: Option<usize>) {
        self.fuse.left = writes;
    }
    fn revive(&mut self) {
        self.fuse = Fuse::default();
    }
    fn discarded(&self, id: &str) -> bool {
        find(&self.trash.join("by-user"), &format!("# broken {id}\n")).is_some()
    }
    fn aside(&self) -> String {
        let mut all: String = (self.hidden.values().chain(&self.older))
            .map(|bytes| String::from_utf8_lossy(bytes))
            .collect();
        everything(&self.trash.join("aside"), &mut all);
        all
    }
    fn take_aside(&mut self) -> Option<Content> {
        None
    }
}
