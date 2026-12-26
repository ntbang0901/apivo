//! Dataset từ dòng lệnh: tìm file dataset, chỗ đệm và dữ liệu cho các vòng.

mod rows;

use std::{
    env,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_dataset::{Cache, ResultStore, private_dir};
use s1post_store::{Doc, Entry, Workspace, dataset_file};
use tempfile::TempDir;

use crate::vault;

pub use rows::{RowsAsked, run_rows};

/// Trần của bản đệm, bằng mặc định trong cài đặt của app.
const CACHE_LIMIT: u64 = 10 << 30;

pub struct Found {
    pub doc: s1post_store::DatasetDoc,
    /// Đường dẫn file của các nguồn tính từ đây.
    pub root: PathBuf,
}

/// `wanted` là đường dẫn file dataset, hoặc ID hay tên trong workspace chứa thư mục hiện tại, rồi tới
/// workspace chứa `near`.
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
    let lower = wanted.to_lowercase();
    let found: Vec<&Entry> = entries
        .filter(|entry| entry.id == wanted || entry.doc.name().to_lowercase() == lower)
        .collect();
    let by_id = found.iter().find(|entry| entry.id == wanted);
    match (by_id, &found[..]) {
        (Some(entry), _) | (None, [entry]) => of(entry, &root),
        (None, []) => bail!("không có dataset nào tên {wanted}"),
        (None, many) => {
            let files: Vec<_> = many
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
    let root = place.parent().unwrap_or(Path::new(".")).to_owned();
    Ok(Found { doc, root })
}

fn of(entry: &Entry, root: &Path) -> Result<Found> {
    if let Some(problem) = &entry.problem {
        bail!("{}: {}", entry.path.display(), problem.message);
    }
    let Doc::Dataset(doc) = entry.doc.as_ref() else {
        bail!("{} không phải dataset", entry.path.display());
    };
    Ok(Found {
        doc: (**doc).clone(),
        root: root.to_owned(),
    })
}

/// Bản đệm dùng chung với app, còn kết quả của câu nằm trong thư mục tạm riêng của lần chạy này.
pub struct Shelf {
    cache: Cache,
    temp: TempDir,
}

impl Shelf {
    pub fn open() -> Result<Self> {
        let temp = tempfile::Builder::new()
            .prefix("s1post-")
            .tempdir()
            .context("không tạo được thư mục tạm")?;
        // Máy CI có thể không cho ghi vào thư mục của app.
        let shared = vault::data_dir().ok().map(|dir| dir.join("datasets"));
        let dir = match shared.filter(|dir| private_dir(dir).is_ok()) {
            Some(dir) => dir,
            None => temp.path().join("cache"),
        };
        Ok(Self {
            cache: Cache::new(dir, CACHE_LIMIT),
            temp,
        })
    }

    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    pub fn results(&self) -> ResultStore {
        ResultStore::new(self.temp.path().join("results"))
    }
}
