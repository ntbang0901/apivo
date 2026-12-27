//! Monitor của workspace. Chúng không nằm trong cây: mỗi monitor là một file ở `monitors/`, và
//! chỉ nhắc tới collection qua ID.

use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde_json::{Map, Value};

use super::{
    Problem, StoreError, Workspace, disk,
    load::list,
    naming::{EXTENSION, free_name, slug, taken},
};
use crate::{MonitorDoc, compact, new_id};

/// Thư mục chứa monitor, tính từ gốc workspace.
pub const MONITORS: &str = "monitors";

/// Một monitor đang nằm trên đĩa.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorEntry {
    pub id: String,
    pub path: PathBuf,
    pub doc: Arc<MonitorDoc>,
    /// Đổi mỗi khi nội dung file đổi.
    pub revision: String,
    pub problem: Option<Problem>,
}

/// Đọc chữ của một monitor đã xóa. Chữ hỏng thì ra một monitor trống.
pub fn parse_monitor(text: &str) -> MonitorDoc {
    let mut doc = disk::parse::<MonitorDoc>(text).unwrap_or_default();
    doc.extra.remove("id");
    doc
}

/// Chỉ đọc `monitors/`, cho đồng hồ: nó xem lại lịch liên tục mà không cần cả workspace.
pub fn read_monitors(root: &Path) -> Result<Vec<MonitorEntry>, StoreError> {
    let mut found: Vec<MonitorEntry> = vec![];
    let mut seen = HashSet::new();
    for path in list(&root.join(MONITORS))?.files {
        let mut entry = read(root, &path)?;
        if !seen.insert(entry.id.clone()) {
            let first = found.iter().find(|first| first.id == entry.id);
            let first = first.and_then(|first| first.path.file_name());
            entry.problem = Some(Problem {
                message: format!(
                    "trùng ID với {}. Sửa dòng `id` hoặc xóa một trong hai file",
                    first.unwrap_or_default().to_string_lossy()
                ),
                line: None,
                column: None,
            });
            entry.id = path_id(root, &path);
        }
        found.push(entry);
    }
    Ok(found)
}

fn read(root: &Path, path: &Path) -> Result<MonitorEntry, StoreError> {
    let bytes = disk::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let (mut doc, problem) = match disk::parse::<MonitorDoc>(&text) {
        Ok(doc) => (doc, None),
        // File trống là một monitor chưa có gì, chưa phải file hỏng.
        Err(_) if text.trim().is_empty() => (MonitorDoc::default(), None),
        Err(problem) => (MonitorDoc::default(), Some(problem)),
    };
    let id = match doc.extra.remove("id") {
        Some(Value::String(id)) if !id.is_empty() => id,
        // File đang dở, chẳng hạn còn dấu xung đột của Git, vẫn phải nhận ra là monitor nào để máy
        // đang bật nó biết mà báo.
        _ => written_id(&text).unwrap_or_else(|| path_id(root, path)),
    };
    if doc.name.is_empty() {
        doc.name = stem.into_owned();
    }
    Ok(MonitorEntry {
        id,
        path: path.to_owned(),
        doc: Arc::new(doc),
        revision: disk::revision(&bytes),
        problem,
    })
}

fn written_id(text: &str) -> Option<String> {
    let line = text.lines().find_map(|line| line.strip_prefix("id:"))?;
    let id = line.trim().trim_matches(['\'', '"']);
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    plain.then(|| id.to_owned())
}

fn path_id(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    crate::id_from(&relative.to_string_lossy())
}

/// Một file mới mang tên này, đã tạo sẵn: app và lệnh ở terminal có thể cùng tạo monitor trùng tên, mà
/// tên chỉ mới chọn chứ chưa giữ thì bên ghi sau đè mất file của bên ghi trước.
fn claim(dir: &Path, name: &str) -> Result<PathBuf, StoreError> {
    disk::make_dir(dir)?;
    loop {
        let path = dir
            .join(free_name(name, &taken(dir)))
            .with_extension(EXTENSION);
        match fs::File::create_new(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(disk::at(&path)(error)),
        }
    }
}

/// Đưa nội dung vào file vừa giữ. Không được, chẳng hạn hết đĩa, thì không để lại một monitor trống.
fn fill(path: &Path, put: impl FnOnce(&Path) -> Result<(), StoreError>) -> Result<(), StoreError> {
    put(path).inspect_err(|_| {
        let _ = fs::remove_file(path);
    })
}

/// `id` đứng đầu file.
fn text_of(id: &str, doc: &MonitorDoc) -> Result<String, StoreError> {
    let mut map = Map::from_iter([("id".to_owned(), Value::String(id.to_owned()))]);
    if let Value::Object(rest) = compact::to_value(doc).map_err(disk::unwritable)? {
        map.extend(rest.into_iter().filter(|(key, _)| key != "id"));
    }
    disk::to_yaml(&map)
}

impl Workspace {
    /// Theo thứ tự tên file.
    pub fn monitors(&self) -> &[MonitorEntry] {
        &self.monitors
    }

    pub fn monitor(&self, id: &str) -> Result<&MonitorEntry, StoreError> {
        self.monitors
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| StoreError::NotFound(id.to_owned()))
    }

    /// Ghi một monitor, `id` trống là tạo mới. `expected` là bản người dùng đang sửa; file trên đĩa
    /// khác đi thì trả về `Conflict` và không ghi gì. Trả về ID.
    pub fn save_monitor(
        &mut self,
        id: Option<&str>,
        doc: &MonitorDoc,
        expected: Option<&str>,
    ) -> Result<String, StoreError> {
        let dir = self.root.join(MONITORS);
        let (id, path) = match id {
            None => {
                let id = new_id();
                let text = text_of(&id, doc)?;
                fill(&claim(&dir, &doc.name)?, |path| disk::write(path, &text))?;
                self.reload_monitors()?;
                return Ok(id);
            }
            Some(id) => {
                let entry = self.monitor(id)?;
                if let Some(problem) = &entry.problem {
                    return Err(StoreError::Broken(problem.message.clone()));
                }
                let on_disk = match fs::read(&entry.path) {
                    Ok(bytes) => disk::revision(&bytes),
                    Err(_) => String::new(),
                };
                if on_disk != entry.revision
                    || expected.is_some_and(|expected| expected != entry.revision)
                {
                    return Err(StoreError::Conflict { id: id.to_owned() });
                }
                let path = if slug(&doc.name) == slug(&entry.doc.name) {
                    entry.path.clone()
                } else {
                    let target = claim(&dir, &doc.name)?;
                    fill(&target, |target| disk::relocate(&entry.path, target))?;
                    target
                };
                (id.to_owned(), path)
            }
        };
        disk::write(&path, &text_of(&id, doc)?)?;
        self.reload_monitors()?;
        Ok(id)
    }

    /// Xóa file của monitor và trả lại nội dung cùng đường dẫn trong workspace, để khôi phục được
    /// bằng [`Workspace::put_monitor`].
    pub fn take_monitor(&mut self, id: &str) -> Result<(String, String), StoreError> {
        let path = self.monitor(id)?.path.clone();
        let bytes = disk::read(&path)?;
        disk::discard(&path).map_err(disk::at(&path))?;
        self.reload_monitors()?;
        let place = path.strip_prefix(&self.root).unwrap_or(&path);
        Ok((
            String::from_utf8_lossy(&bytes).into_owned(),
            place.to_string_lossy().into_owned(),
        ))
    }

    /// Ghi lại đúng nội dung một monitor đã xóa, về file cũ nếu chỗ đó còn trống.
    pub fn put_monitor(&mut self, text: &str, place: &str) -> Result<(), StoreError> {
        let dir = self.root.join(MONITORS);
        let old = self.root.join(place);
        let path = if old.starts_with(&dir) && old != dir && !old.exists() {
            old
        } else {
            let name = disk::parse::<MonitorDoc>(text).map(|doc| doc.name);
            let stem = old
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned());
            let name = name.ok().filter(|name| !name.is_empty()).or(stem);
            claim(&dir, &name.unwrap_or_default())?
        };
        fill(&path, |path| disk::write(path, text))?;
        self.reload_monitors()
    }

    pub(super) fn reload_monitors(&mut self) -> Result<(), StoreError> {
        let found = read_monitors(&self.root)?;
        if found != self.monitors {
            self.unseen.monitors = true;
            self.monitors = found;
        }
        Ok(())
    }
}
