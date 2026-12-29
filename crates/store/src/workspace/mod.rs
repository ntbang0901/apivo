//! A folder on disk holding collections, environments and mocks.
//!
//! The tree in memory always follows what is on disk. On save, a file is only overwritten if it is
//! still as the app read it; otherwise someone edited it from outside and the user has to be asked.

mod batch;
mod beside;
mod comments;
mod disk;
mod edit;
mod link;
mod load;
mod mock_carried;
mod mock_files;
mod monitor;
mod naming;
mod raw;
mod raw_text;
mod rename;
mod shared;
mod yaml_errors;

pub(crate) use disk::parse;
pub use disk::write as write_atomically;
pub use naming::is_portable;
pub(crate) use naming::slug;

use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Doc, HeaderPreset, Kind, Tree, tree::new_id};

pub use batch::Save;
pub use beside::MONITOR_KIND;
pub(crate) use comments::carry;
pub use disk::as_yaml;
pub(crate) use disk::{item_text, read_item};
pub use edit::{Placed, Removed};
pub use load::{dataset_file, write_dataset_file};
pub use mock_carried::carries_only_its_files;
pub use mock_files::{
    carry_mock_files, is_mock_helper, is_mock_scenario, mock_files_at_run, shared_mock_files,
};
pub use monitor::{MONITORS, MonitorEntry, parse_monitor, read_monitors};
pub use raw::{Content, Raw, content_from_yaml, content_of, content_yaml, settle_files};
pub use shared::{EARLIER_SHARED_FILE, SHARED_DIRS, SHARED_FILE, is_shared_path, shared_file_in};

/// The file at the root holding the name and what the whole workspace shares.
pub const MANIFEST: &str = "apivo.yaml";
/// The manifest of a workspace made under the earlier name. It stays in the user's repository under
/// that name until they ask to rename it, because the earlier version looks for it.
pub const EARLIER_MANIFEST: &str = "s1post.yaml";

/// Whether `path`, relative to the workspace root, is a manifest under either name.
pub fn is_manifest_path(path: &str) -> bool {
    path == MANIFEST || path == EARLIER_MANIFEST
}

/// The name of the manifest of the workspace in `root`; the current one when there is none yet.
pub fn manifest_in(root: &Path) -> &'static str {
    if !root.join(MANIFEST).is_file() && root.join(EARLIER_MANIFEST).is_file() {
        EARLIER_MANIFEST
    } else {
        MANIFEST
    }
}
pub(crate) const COLLECTIONS: &str = "collections";
pub(crate) const ENVIRONMENTS: &str = "environments";
pub(crate) const DATASETS: &str = "datasets";
pub(crate) const MOCKS: &str = "mocks";
/// Fixed ID of the globals, since each workspace has only one set.
pub const GLOBALS: &str = "globals";
/// Changes when the storage layout changes so much that an old app cannot read it.
pub(crate) const FORMAT: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error("this item is not in the workspace; it may have just been deleted")]
    NotFound(String),
    #[error("the file was changed outside the app after it was opened")]
    Conflict { id: String },
    #[error("the file cannot be read, so it cannot be edited in the app yet: {0}")]
    Broken(String),
    #[error("{0}")]
    Refused(String),
    #[error(
        "this folder was saved by a newer app (format {0}). Update the app, then open it again"
    )]
    Newer(u32),
}

/// The manifest file at the workspace root.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    /// Version of the storage layout, in `apivo.yaml`.
    #[serde(rename = "apivo", skip_serializing_if = "is_unset")]
    pub format: u32,
    /// The same in `s1post.yaml`, which keeps its key so the earlier version can still read it.
    #[serde(rename = "s1post", skip_serializing_if = "is_unset")]
    pub earlier_format: u32,
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(rename = "headerPresets", skip_serializing_if = "Vec::is_empty")]
    pub header_presets: Vec<HeaderPreset>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn is_unset(format: &u32) -> bool {
    *format == 0
}

impl Manifest {
    /// Reads the text of a manifest. `None` when it is broken.
    pub fn parse(text: &str) -> Option<Self> {
        disk::parse(text).ok()
    }

    /// The current layout version, under the key that the file named `name` uses.
    fn stamped(self, name: &str) -> Self {
        let earlier = name == EARLIER_MANIFEST;
        Self {
            format: if earlier { 0 } else { FORMAT },
            earlier_format: if earlier { FORMAT } else { 0 },
            ..self
        }
    }
}

/// One item on disk.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub parent: Option<String>,
    pub kind: Kind,
    /// The file holding the item. For collections and folders it is the description file inside
    /// their directory.
    pub path: PathBuf,
    pub order: i64,
    /// Every part, including those taken from the original.
    pub doc: Arc<Doc>,
    /// Changes whenever the content does. A linked request also changes with its original.
    pub revision: String,
    pub children: Vec<String>,
    pub problem: Option<Problem>,
    /// A linked request whose original is gone, or whose chain forms a loop.
    pub lost_origin: bool,
    /// Exactly what is in the file.
    raw: Arc<Doc>,
    /// Fingerprint of the file content, first in `revision`.
    file: String,
    stamp: load::Stamp,
}

impl Entry {
    /// Exactly what is in the file: a linked request only has the parts written there.
    pub fn written(&self) -> &Arc<Doc> {
        &self.raw
    }

    /// Modification time and size of the file when read, to avoid asking the disk again. Empty when
    /// there is no file.
    pub fn stamp(&self) -> Option<(std::time::SystemTime, u64)> {
        self.stamp
    }
}

/// Why a file cannot be used, with where it is wrong so the user can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    pub line: Option<u64>,
    pub column: Option<u64>,
}

/// Where to place an item in the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// `None` is the outermost level, which holds only collections and environments.
    pub parent: Option<String>,
    /// Position in the list of children. `None` is the end.
    pub index: Option<usize>,
}

/// What differs after reading from disk again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    /// The order or the position in the tree changed.
    pub moved: bool,
    /// A monitor was added, edited or deleted.
    pub monitors: bool,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn add(&mut self, next: &Self) {
        // Deleted then added again with the same ID is replaced content, not a loss.
        let (replaced, added) = split(&next.added, &self.removed);
        let (never_seen, removed) = split(&next.removed, &self.added);
        self.moved |= next.moved || !replaced.is_empty();
        self.monitors |= next.monitors;
        for (all, gone) in [
            (&mut self.removed, &replaced),
            (&mut self.added, &never_seen),
            (&mut self.changed, &removed),
        ] {
            if !gone.is_empty() {
                *all = split(all, gone).1;
            }
        }
        self.removed.extend(removed);
        self.added.extend(added);
        for ids in [&next.changed, &replaced] {
            let fresh = split(ids, &self.changed).1;
            self.changed.extend(fresh);
        }
    }
}

/// The IDs in `known`, and the rest.
fn split(ids: &[String], known: &[String]) -> (Vec<String>, Vec<String>) {
    // Gathering hundreds of additions into one change makes `known` long, so do not walk it when
    // there is no need.
    if ids.is_empty() || known.is_empty() {
        return (vec![], ids.to_vec());
    }
    let known: HashSet<&String> = known.iter().collect();
    ids.iter().cloned().partition(|id| known.contains(id))
}

#[derive(Debug)]
pub struct Workspace {
    root: PathBuf,
    manifest: Manifest,
    entries: HashMap<String, Entry>,
    collections: Vec<String>,
    environments: Vec<String>,
    monitors: Vec<MonitorEntry>,
    datasets: Vec<String>,
    mocks: Vec<String>,
    /// Changes nobody has collected yet.
    unseen: Change,
}

impl Workspace {
    /// Creates a workspace in a folder. A folder with other files works too, for example a code
    /// repository.
    pub fn create(root: impl Into<PathBuf>, name: &str) -> Result<Self, StoreError> {
        let root = root.into();
        let path = root.join(MANIFEST);
        if path.exists() || root.join(EARLIER_MANIFEST).exists() {
            return Err(StoreError::Refused(format!(
                "{} is already a workspace. Open it instead of creating a new one",
                root.display()
            )));
        }
        let manifest = Manifest {
            format: FORMAT,
            id: new_id(),
            name: name.trim().to_owned(),
            ..Manifest::default()
        };
        disk::make_dir(&root)?;
        disk::write(&path, &disk::to_yaml(&manifest)?)?;
        Self::open(root)
    }

    /// The places at the root that hold items, to ask Git about exactly the workspace's part.
    /// `proto` is where the app copies gRPC definitions; without it gRPC items break on a
    /// colleague's machine. It is not in `own_paths`, because the user may already have a folder of
    /// that name, and deleting the workspace must not delete it too.
    pub const ITEM_PATHS: [&str; 6] = [
        COLLECTIONS,
        ENVIRONMENTS,
        DATASETS,
        MOCKS,
        "proto",
        "globals.yaml",
    ];

    pub fn is_workspace(root: &Path) -> bool {
        root.join(manifest_in(root)).is_file()
    }

    /// Files and folders at the root that the app creates and that exist on disk. Everything else
    /// belongs to the user.
    pub fn own_paths(root: &Path) -> Vec<PathBuf> {
        let globals = PathBuf::from(GLOBALS).with_extension(naming::EXTENSION);
        [
            Path::new(MANIFEST),
            Path::new(EARLIER_MANIFEST),
            Path::new(COLLECTIONS),
            Path::new(ENVIRONMENTS),
            Path::new(MONITORS),
            Path::new(DATASETS),
            Path::new(MOCKS),
            globals.as_path(),
        ]
        .iter()
        .map(|name| root.join(name))
        .filter(|path| path.exists())
        .collect()
    }

    /// An unaccented folder name, usable on every operating system, for a workspace with this name.
    pub fn folder_name(name: &str) -> String {
        naming::slug(name)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn set_manifest(&mut self, manifest: Manifest) -> Result<(), StoreError> {
        let name = manifest_in(&self.root);
        let manifest = Manifest {
            id: self.manifest.id.clone(),
            ..manifest
        }
        .stamped(name);
        disk::write(&self.root.join(name), &disk::to_yaml(&manifest)?)?;
        self.manifest = manifest;
        Ok(())
    }

    /// Every change since the last call, the app's own writes included, to report to the interface.
    pub fn take_change(&mut self) -> Change {
        std::mem::take(&mut self.unseen)
    }

    /// IDs of the collections, in tree order.
    pub fn collections(&self) -> &[String] {
        &self.collections
    }

    pub fn mocks(&self) -> &[String] {
        &self.mocks
    }

    pub fn environments(&self) -> &[String] {
        &self.environments
    }

    pub fn datasets(&self) -> &[String] {
        &self.datasets
    }

    /// Every item, in no particular order.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }

    pub fn get(&self, id: &str) -> Result<&Entry, StoreError> {
        self.entries
            .get(id)
            .ok_or_else(|| StoreError::NotFound(id.to_owned()))
    }

    /// From an item up to its collection, the item first.
    pub fn lineage(&self, id: &str) -> Vec<&Entry> {
        let mut line = vec![];
        let mut next = self.entries.get(id);
        while let Some(entry) = next {
            line.push(entry);
            next = entry.parent.as_ref().and_then(|id| self.entries.get(id));
        }
        line
    }

    /// An item with everything inside. Broken files are skipped.
    pub fn tree(&self, id: &str) -> Result<Tree, StoreError> {
        let entry = self.get(id)?;
        Ok(Tree {
            id: entry.id.clone(),
            doc: entry.doc.clone(),
            children: entry
                .children
                .iter()
                .filter_map(|id| self.entries.get(id))
                .filter(|child| child.problem.is_none())
                .filter_map(|child| self.tree(&child.id).ok())
                .collect(),
        })
    }

    fn siblings(&self, parent: Option<&str>, kind: Kind) -> &[String] {
        match parent {
            Some(id) => self
                .entries
                .get(id)
                .map(|entry| entry.children.as_slice())
                .unwrap_or_default(),
            None if kind == Kind::Environment => &self.environments,
            None if kind == Kind::Dataset => &self.datasets,
            None if kind == Kind::Mock => &self.mocks,
            None => &self.collections,
        }
    }
}
