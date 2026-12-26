//! Dataset từ dòng lệnh: tìm file dataset, chỗ đệm, dữ liệu cho các vòng và `pm.datasets`.

mod rows;
mod scripts;

use std::{
    env,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_dataset::{Cache, ResultStore, chosen, private_dir};
use s1post_store::{DatasetDoc, Doc, Entry, Workspace, dataset_file, new_id};

use crate::vault;

pub use rows::{RowsAsked, run_rows};
pub use scripts::{ForScripts, for_scripts};

/// Trần của bản đệm, bằng mặc định trong cài đặt của app.
const CACHE_LIMIT: u64 = 10 << 30;

pub struct Found {
    pub id: String,
    pub doc: DatasetDoc,
    /// Đường dẫn file của các nguồn tính từ đây.
    pub root: PathBuf,
}

/// `wanted` là đường dẫn file dataset, hoặc ID hay tên trong workspace.
pub fn find(wanted: &str, near: Option<&Path>) -> Result<Found> {
    let path = Path::new(wanted);
    if path
        .extension()
        .is_some_and(|end| end == "yaml" || end == "yml")
    {
        let place = path
            .canonicalize()
            .with_context(|| format!("không thấy file {wanted}"))?;
        return read(&place);
    }
    in_workspace(wanted, near)
}

/// Tìm trong workspace chứa thư mục hiện tại, rồi tới workspace chứa `near`. Không bao giờ coi
/// `wanted` là đường dẫn, vì script cũng gọi vào đây.
fn in_workspace(wanted: &str, near: Option<&Path>) -> Result<Found> {
    let here = env::current_dir().context("không mở được thư mục hiện tại")?;
    let root = [Some(here.as_path()), near]
        .into_iter()
        .flatten()
        .find_map(|start| {
            let start = start.canonicalize().ok()?;
            let found = start.ancestors().find(|dir| Workspace::is_workspace(dir))?;
            Some(found.to_owned())
        })
        .ok_or_else(|| {
            anyhow!("không thấy workspace ở đây, hãy ghi đường dẫn file dataset thay cho {wanted}")
        })?;
    let space = Workspace::open(&root)?;
    let entries = space.datasets().iter().filter_map(|id| space.get(id).ok());
    match chosen(entries, wanted, |entry| (&entry.id, entry.doc.name())) {
        Ok(entry) => of(entry, &root),
        Err(same) if same.is_empty() => bail!("không có dataset nào tên {wanted}"),
        Err(same) => {
            let files: Vec<_> = same
                .iter()
                .filter_map(|entry| entry.path.strip_prefix(&root).ok())
                .map(|path| path.display().to_string())
                .collect();
            bail!(
                "có nhiều dataset tên {wanted}, hãy ghi đường dẫn: {}",
                files.join(", ")
            )
        }
    }
}

/// File trong `datasets/` của một workspace thì đường dẫn nguồn tính từ workspace, file khác thì tính
/// từ thư mục của nó.
fn read(place: &Path) -> Result<Found> {
    let inside = place.ancestors().find(|dir| Workspace::is_workspace(dir));
    if let Some(root) = inside {
        let space = Workspace::open(root)?;
        let mut entries = space.datasets().iter().filter_map(|id| space.get(id).ok());
        if let Some(entry) = entries.find(|entry| entry.path == place) {
            return of(entry, root);
        }
    }
    let doc = dataset_file(place).with_context(|| place.display().to_string())?;
    let id = doc.extra.get("id").and_then(|id| id.as_str());
    Ok(Found {
        id: id.unwrap_or_default().to_owned(),
        root: place.parent().unwrap_or(Path::new(".")).to_owned(),
        doc,
    })
}

fn of(entry: &Entry, root: &Path) -> Result<Found> {
    if let Some(problem) = &entry.problem {
        bail!("{}: {}", entry.path.display(), problem.message);
    }
    let Doc::Dataset(doc) = entry.doc.as_ref() else {
        bail!("{} không phải dataset", entry.path.display());
    };
    Ok(Found {
        id: entry.id.clone(),
        doc: (**doc).clone(),
        root: root.to_owned(),
    })
}

/// Chỗ đệm và chỗ giữ kết quả của một lệnh. Chưa dùng tới dataset thì không tạo gì trên đĩa.
#[derive(Clone)]
pub struct Shelf(Arc<Folders>);

struct Folders {
    /// Riêng của lệnh này, xóa khi lệnh xong.
    temp: PathBuf,
    cache: OnceLock<PathBuf>,
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp);
    }
}

impl Shelf {
    pub fn new() -> Self {
        Self(Arc::new(Folders {
            temp: env::temp_dir().join(format!("s1post-{}", new_id())),
            cache: OnceLock::new(),
        }))
    }

    /// Bản đệm dùng chung với app. Máy CI có thể không cho ghi vào đó.
    pub fn cache(&self) -> Cache {
        let dir = self.0.cache.get_or_init(|| {
            let shared = vault::data_dir().ok().map(|dir| dir.join("datasets"));
            shared
                .filter(|dir| private_dir(dir).is_ok())
                .unwrap_or_else(|| self.0.temp.join("cache"))
        });
        Cache::new(dir, CACHE_LIMIT)
    }

    pub fn results(&self) -> ResultStore {
        ResultStore::new(self.0.temp.join("results"))
    }
}
