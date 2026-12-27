//! Dataset từ dòng lệnh: tìm file dataset, chỗ đệm, dữ liệu cho các vòng và `pm.datasets`.

mod command;
mod rows;
mod scripts;
mod source;
mod view;

use std::{
    env,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use anyhow::{Context, Result, bail};
use s1post_dataset::{Cache, ResultStore, Trouble, chosen, private_dir};
use s1post_store::{
    DatasetDoc, Doc, Entry, Problem, Workspace, dataset_file, new_id, write_dataset_file,
};

use crate::machine;

pub use command::command;
pub use rows::{RowsAsked, run_rows};
pub use scripts::{ForScripts, for_scripts};

/// Trần của bản đệm, bằng mặc định trong cài đặt của app.
const CACHE_LIMIT: u64 = 10 << 30;

pub struct Found {
    pub id: String,
    pub doc: DatasetDoc,
    /// Đường dẫn file của các nguồn tính từ đây.
    pub root: PathBuf,
    /// File của chính dataset.
    pub path: PathBuf,
    /// Nằm trong `datasets/` của workspace `root`, nên được ghi qua workspace.
    listed: bool,
    /// Vì sao file đang hỏng. `doc` khi đó chỉ còn tên.
    pub problem: Option<String>,
}

/// `wanted` là đường dẫn file dataset, hoặc ID hay tên trong workspace.
pub fn find(wanted: &str, near: Option<&Path>) -> Result<Found> {
    find_even_broken(wanted, near).and_then(working)
}

/// Như [`find`], nhận cả file đang hỏng để còn xóa được nó.
fn find_even_broken(wanted: &str, near: Option<&Path>) -> Result<Found> {
    let path = Path::new(wanted);
    if path
        .extension()
        .is_some_and(|end| end == "yaml" || end == "yml")
    {
        let place = path
            .canonicalize()
            .map_err(|_| Trouble::missing(format!("không thấy file {wanted}")))?;
        return read(&place);
    }
    in_workspace(wanted, near)
}

/// Tìm trong workspace chứa thư mục hiện tại, rồi tới workspace chứa `near`. Không bao giờ coi
/// `wanted` là đường dẫn, vì script cũng gọi vào đây.
fn in_workspace(wanted: &str, near: Option<&Path>) -> Result<Found> {
    let Some(root) = workspace_near(near) else {
        bail!("không thấy workspace ở đây, hãy ghi đường dẫn file dataset thay cho {wanted}");
    };
    let space = Workspace::open(&root)?;
    let entries = space.datasets().iter().filter_map(|id| space.get(id).ok());
    match chosen(entries, wanted, |entry| (&entry.id, entry.doc.name())) {
        Ok(entry) => of(entry, &root),
        Err(same) if same.is_empty() => {
            Err(Trouble::missing(unknown(&space, &root, wanted)).into())
        }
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

/// File hỏng không đọc được tên bên trong, nên phải chỉ ra để người dùng gõ đường dẫn.
fn unknown(space: &Workspace, root: &Path, wanted: &str) -> String {
    let broken: Vec<_> = space
        .datasets()
        .iter()
        .filter_map(|id| space.get(id).ok())
        .filter(|entry| entry.problem.is_some())
        .filter_map(|entry| entry.path.strip_prefix(root).ok())
        .map(|path| path.display().to_string())
        .collect();
    let mut said = format!("không có dataset nào tên {wanted}");
    if !broken.is_empty() {
        said += &format!(
            ". File đang hỏng nên chưa đọc được tên: {}",
            broken.join(", ")
        );
    }
    said
}

/// Mọi dataset mà script được thấy: các file đưa bằng `--dataset`, không có thì của workspace.
fn visible(files: &[PathBuf], near: Option<&Path>, near_first: bool) -> Result<Vec<Found>> {
    if !files.is_empty() {
        let read = |file: &PathBuf| find(&file.to_string_lossy(), None);
        return files.iter().map(read).collect();
    }
    let own = near.filter(|dir| near_first && Workspace::is_workspace(dir));
    let Some(root) = own.map(Path::to_owned).or_else(|| workspace_near(near)) else {
        return Ok(vec![]);
    };
    let space = Workspace::open(&root)?;
    let entries = space.datasets().iter().filter_map(|id| space.get(id).ok());
    entries.map(|entry| of(entry, &root)).collect()
}

fn workspace_near(near: Option<&Path>) -> Option<PathBuf> {
    let here = env::current_dir().ok();
    [here.as_deref(), near]
        .into_iter()
        .flatten()
        .find_map(|start| {
            let start = start.canonicalize().ok()?;
            let found = start.ancestors().find(|dir| Workspace::is_workspace(dir))?;
            Some(found.to_owned())
        })
}

fn working(found: Found) -> Result<Found> {
    match found.problem {
        Some(problem) => bail!("file dataset {} đang hỏng: {problem}", found.doc.name),
        None => Ok(found),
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
        path: place.to_owned(),
        listed: false,
        problem: None,
        doc,
    })
}

fn of(entry: &Entry, root: &Path) -> Result<Found> {
    let Doc::Dataset(doc) = entry.doc.as_ref() else {
        bail!("{} không phải dataset", entry.path.display());
    };
    Ok(Found {
        id: entry.id.clone(),
        doc: (**doc).clone(),
        root: root.to_owned(),
        path: entry.path.clone(),
        listed: true,
        problem: entry.problem.as_ref().map(located),
    })
}

pub(super) fn located(problem: &Problem) -> String {
    match problem.line {
        Some(line) => format!("dòng {line}: {}", problem.message),
        None => problem.message.clone(),
    }
}

/// Ghi lại dataset vừa sửa vào đúng file của nó.
fn save(found: &Found) -> Result<()> {
    if !found.listed {
        return Ok(write_dataset_file(&found.path, &found.id, &found.doc)?);
    }
    let mut space = Workspace::open(&found.root)?;
    let doc = Doc::Dataset(Box::new(found.doc.clone()));
    space.save(&found.id, doc, None)?;
    Ok(())
}

/// Chỗ đệm và chỗ giữ kết quả của một lệnh. Chưa dùng tới dataset thì không tạo gì trên đĩa.
#[derive(Clone)]
pub struct Shelf(Arc<Folders>);

struct Folders {
    /// Riêng của lệnh này, xóa khi lệnh xong.
    temp: PathBuf,
    cache: OnceLock<PathBuf>,
    results: OnceLock<ResultStore>,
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
            results: OnceLock::new(),
        }))
    }

    /// Bản đệm dùng chung với app. Máy CI có thể không cho ghi vào đó.
    pub fn cache(&self) -> Cache {
        let dir = self.0.cache.get_or_init(|| {
            let shared = machine::data_dir().ok().map(|dir| dir.join("datasets"));
            shared
                .filter(|dir| private_dir(dir).is_ok())
                .unwrap_or_else(|| self.0.temp.join("cache"))
        });
        Cache::new(dir, CACHE_LIMIT)
    }

    pub fn results(&self) -> ResultStore {
        let store = || ResultStore::new(self.0.temp.join("results"));
        self.0.results.get_or_init(store).clone()
    }
}
