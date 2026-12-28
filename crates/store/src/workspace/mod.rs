//! Một thư mục trên đĩa chứa collection, environment và mock.
//!
//! Cây trong bộ nhớ luôn theo đúng những gì đang nằm trên đĩa. Khi lưu, file chỉ bị ghi đè nếu nó
//! vẫn giống lúc app đọc; khác đi nghĩa là có người sửa từ bên ngoài và phải hỏi người dùng.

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
pub use shared::{SHARED_DIRS, SHARED_FILE, is_shared_path};

/// File ở gốc giữ tên và những gì cả workspace dùng chung.
pub const MANIFEST: &str = "s1post.yaml";
pub(crate) const COLLECTIONS: &str = "collections";
pub(crate) const ENVIRONMENTS: &str = "environments";
pub(crate) const DATASETS: &str = "datasets";
pub(crate) const MOCKS: &str = "mocks";
/// ID cố định của biến toàn cục, vì mỗi workspace chỉ có một.
pub const GLOBALS: &str = "globals";
/// Đổi khi cách lưu thay đổi tới mức bản app cũ không đọc được.
pub(crate) const FORMAT: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error("không có phần tử này trong workspace, có thể nó vừa bị xóa")]
    NotFound(String),
    #[error("file đã bị sửa từ bên ngoài sau khi app mở nó")]
    Conflict { id: String },
    #[error("file không đọc được nên chưa sửa được trong app: {0}")]
    Broken(String),
    #[error("{0}")]
    Refused(String),
    #[error(
        "thư mục này được lưu bằng bản app mới hơn (định dạng {0}). Hãy cập nhật app rồi mở lại"
    )]
    Newer(u32),
}

/// File `s1post.yaml` ở gốc workspace.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    /// Phiên bản của cách lưu.
    pub s1post: u32,
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(rename = "headerPresets", skip_serializing_if = "Vec::is_empty")]
    pub header_presets: Vec<HeaderPreset>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Manifest {
    /// Đọc chữ của một `s1post.yaml`. `None` khi nó hỏng.
    pub fn parse(text: &str) -> Option<Self> {
        disk::parse(text).ok()
    }
}

/// Một phần tử đang nằm trên đĩa.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub parent: Option<String>,
    pub kind: Kind,
    /// File chứa phần tử. Với collection và folder, đây là file mô tả nằm trong thư mục của nó.
    pub path: PathBuf,
    pub order: i64,
    /// Đủ mọi phần, kể cả phần lấy từ bản gốc.
    pub doc: Arc<Doc>,
    /// Đổi mỗi khi nội dung đổi. Bản liên kết đổi theo cả bản gốc.
    pub revision: String,
    pub children: Vec<String>,
    pub problem: Option<Problem>,
    /// Là bản liên kết mà bản gốc không còn, hoặc các bản theo nhau thành vòng.
    pub lost_origin: bool,
    /// Đúng những gì nằm trong file.
    raw: Arc<Doc>,
    /// Dấu nhận ra nội dung file, đứng đầu trong `revision`.
    file: String,
    stamp: load::Stamp,
}

impl Entry {
    /// Đúng những gì nằm trong file: bản liên kết chỉ có phần viết riêng.
    pub fn written(&self) -> &Arc<Doc> {
        &self.raw
    }

    /// Giờ sửa và cỡ của file lúc đọc, để khỏi hỏi đĩa lần nữa. Trống khi file không có.
    pub fn stamp(&self) -> Option<(std::time::SystemTime, u64)> {
        self.stamp
    }
}

/// Lý do một file không dùng được, kèm chỗ sai để người dùng tự sửa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    pub line: Option<u64>,
    pub column: Option<u64>,
}

/// Chỗ đặt một phần tử trong cây.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// `None` là cấp ngoài cùng, nơi chỉ có collection và environment.
    pub parent: Option<String>,
    /// Vị trí trong danh sách con. `None` là cuối danh sách.
    pub index: Option<usize>,
}

/// Khác biệt sau khi đọc lại từ đĩa.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    /// Thứ tự hoặc chỗ đứng trong cây đã đổi.
    pub moved: bool,
    /// Có monitor được thêm, sửa hay xóa.
    pub monitors: bool,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn add(&mut self, next: &Self) {
        // Xóa rồi thêm lại cùng một ID là thay nội dung, không phải mất đi.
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

/// Những ID có trong `known`, và những ID còn lại.
fn split(ids: &[String], known: &[String]) -> (Vec<String>, Vec<String>) {
    // Gom hàng trăm lần thêm vào một thay đổi thì `known` dài dần, nên đừng duyệt nó khi không cần.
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
    /// Khác biệt chưa ai lấy đi.
    unseen: Change,
}

impl Workspace {
    /// Tạo workspace trong một thư mục. Thư mục đã có file khác vẫn dùng được, ví dụ một repo code.
    pub fn create(root: impl Into<PathBuf>, name: &str) -> Result<Self, StoreError> {
        let root = root.into();
        let path = root.join(MANIFEST);
        if path.exists() {
            return Err(StoreError::Refused(format!(
                "{} đã là một workspace. Hãy mở nó thay vì tạo mới",
                root.display()
            )));
        }
        let manifest = Manifest {
            s1post: FORMAT,
            id: new_id(),
            name: name.trim().to_owned(),
            ..Manifest::default()
        };
        disk::make_dir(&root)?;
        disk::write(&path, &disk::to_yaml(&manifest)?)?;
        Self::open(root)
    }

    /// Những chỗ ở gốc chứa phần tử, để hỏi Git đúng phần thuộc workspace.
    /// `proto` là chỗ app chép định nghĩa gRPC vào, thiếu nó thì về máy đồng nghiệp mục gRPC hỏng.
    /// Nó không có trong `own_paths`, vì người dùng có thể đã có sẵn thư mục cùng tên và xóa
    /// workspace thì không được xóa theo.
    pub const ITEM_PATHS: [&str; 6] = [
        COLLECTIONS,
        ENVIRONMENTS,
        DATASETS,
        MOCKS,
        "proto",
        "globals.yaml",
    ];

    pub fn is_workspace(root: &Path) -> bool {
        root.join(MANIFEST).is_file()
    }

    /// Những file và thư mục ở gốc mà app tạo ra và đang có trên đĩa. Mọi thứ khác là của người dùng.
    pub fn own_paths(root: &Path) -> Vec<PathBuf> {
        let globals = PathBuf::from(GLOBALS).with_extension(naming::EXTENSION);
        [
            Path::new(MANIFEST),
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

    /// Tên thư mục không dấu, dùng được trên mọi hệ điều hành, cho một workspace có tên này.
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
        let manifest = Manifest {
            s1post: FORMAT,
            id: self.manifest.id.clone(),
            ..manifest
        };
        disk::write(&self.root.join(MANIFEST), &disk::to_yaml(&manifest)?)?;
        self.manifest = manifest;
        Ok(())
    }

    /// Mọi khác biệt từ lần gọi trước, kể cả do chính app ghi, để báo cho giao diện.
    pub fn take_change(&mut self) -> Change {
        std::mem::take(&mut self.unseen)
    }

    /// ID các collection, theo thứ tự hiện trong cây.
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

    /// Mọi phần tử đang có, không theo thứ tự nào.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }

    pub fn get(&self, id: &str) -> Result<&Entry, StoreError> {
        self.entries
            .get(id)
            .ok_or_else(|| StoreError::NotFound(id.to_owned()))
    }

    /// Từ phần tử lên tới collection chứa nó, phần tử đứng đầu.
    pub fn lineage(&self, id: &str) -> Vec<&Entry> {
        let mut line = vec![];
        let mut next = self.entries.get(id);
        while let Some(entry) = next {
            line.push(entry);
            next = entry.parent.as_ref().and_then(|id| self.entries.get(id));
        }
        line
    }

    /// Phần tử cùng mọi thứ bên trong. File hỏng bị bỏ qua.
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
