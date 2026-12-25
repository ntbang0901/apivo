//! Bản kế hoạch: từng file đã đọc được gì, chưa động tới workspace.

use std::{collections::BTreeSet, path::PathBuf, sync::Arc};

use s1post_exchange::{Bundle, Chosen, DOTENV, Format, Source, Unreadable};
use serde_json::{Map, Value};

use super::{
    Stop, all, diagnose,
    files::{FileSet, Near, base_of},
    gather::{Gathered, explain},
};
use crate::ApiError;

pub(super) struct Plan {
    pub space: String,
    pub rows: Vec<Arc<Row>>,
    /// File trong thư mục mà không định dạng nào nhận.
    pub ignored: Vec<String>,
}

/// Một dòng trong danh sách nhập.
pub(super) struct Row {
    pub id: String,
    pub name: String,
    pub format: Option<&'static dyn Format>,
    pub options: Map<String, Value>,
    pub outcome: Result<Bundle, Unreadable>,
    origin: Option<Origin>,
}

#[derive(Clone)]
struct Origin {
    set: Arc<FileSet>,
    path: String,
}

impl Row {
    pub fn is_dotenv(&self) -> bool {
        self.format.is_some_and(|format| format.id() == DOTENV)
    }

    pub fn disk_path(&self) -> Option<PathBuf> {
        let origin = self.origin.as_ref()?;
        origin.set.disk_path(&origin.path)
    }
}

impl Plan {
    pub fn read(space: String, gathered: Vec<Gathered>, stop: &Stop) -> Result<Self, ApiError> {
        let mut plan = Self {
            space,
            rows: vec![],
            ignored: vec![],
        };
        for (index, one) in gathered.into_iter().enumerate() {
            match one {
                Gathered::Failed { name, message } => plan.rows.push(Arc::new(Row {
                    id: index.to_string(),
                    name,
                    format: None,
                    options: Map::new(),
                    outcome: Err(Unreadable::new(message)),
                    origin: None,
                })),
                Gathered::Set(set) => plan.read_set(index, &Arc::new(set), stop)?,
            }
        }
        Ok(plan)
    }

    fn read_set(&mut self, index: usize, set: &Arc<FileSet>, stop: &Stop) -> Result<(), ApiError> {
        let depth = |path: &str| {
            base_of(path)
                .split('/')
                .filter(|part| !part.is_empty())
                .count()
        };
        let mut paths = set.picked.clone();
        // File mô tả cả một thư mục nằm ở cấp ngoài, nên đọc trước để biết file nào thuộc về nó.
        paths.sort_by_key(|path| depth(path));
        let mut found: Vec<(String, Row)> = vec![];
        let mut used: BTreeSet<String> = BTreeSet::new();
        let mut ignored = set.skipped.clone();
        for path in paths {
            if stop.is_stopped() {
                return Err(ApiError::refused("đã hủy"));
            }
            if used.contains(&path) {
                continue;
            }
            let id = format!("{index}/{path}");
            let origin = Origin {
                set: set.clone(),
                path: path.clone(),
            };
            let Some((row, taken)) = read_file(id, origin, None) else {
                ignored.push(path);
                continue;
            };
            found.push((path.clone(), row));
            used.extend(taken.into_iter().filter(|other| *other != path));
        }
        // Một file đứng trước có thể thuộc về file đứng sau, ví dụ request nằm cạnh file mô tả collection.
        found.retain(|(path, _)| !used.contains(path));
        ignored.retain(|path| !used.contains(path) && !is_known_leftover(path));
        self.rows
            .extend(found.into_iter().map(|(_, row)| Arc::new(row)));
        self.ignored.extend(ignored);
        Ok(())
    }

    /// Bản kế hoạch với một file được đọc lại theo lựa chọn mới.
    pub fn with_options(&self, file: &str, options: Map<String, Value>) -> Result<Self, ApiError> {
        let gone = || ApiError::not_found("file này không còn trong lần nhập");
        let at = self
            .rows
            .iter()
            .position(|row| row.id == file)
            .ok_or_else(gone)?;
        let old = &self.rows[at];
        let (Some(origin), Some(format)) = (old.origin.clone(), old.format) else {
            return Err(gone());
        };
        let (row, _) =
            read_file(old.id.clone(), origin, Some((format, options))).ok_or_else(gone)?;
        let mut rows = self.rows.clone();
        rows[at] = Arc::new(row);
        Ok(Self {
            space: self.space.clone(),
            rows,
            ignored: self.ignored.clone(),
        })
    }
}

/// Mục lục trong bản sao lưu của Postman và file gốc của một workspace: không có gì để nhập, mà báo
/// "bỏ qua" thì người dùng lại tưởng mất dữ liệu.
fn is_known_leftover(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    ["archive.json", "s1post.yaml"].contains(&name)
}

/// `None` khi không nhận ra một file nằm trong thư mục. File được chỉ đích danh thì luôn có một dòng.
fn read_file(
    id: String,
    origin: Origin,
    chosen: Option<(&'static dyn Format, Map<String, Value>)>,
) -> Option<(Row, BTreeSet<String>)> {
    let Origin { set, path } = &origin;
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = match (set.label.as_str(), path.as_str()) {
        ("", path) => path.to_owned(),
        (label, path) => format!("{label}/{path}"),
    };
    let row = |format, options, outcome, origin| Row {
        id,
        name,
        format,
        options,
        outcome,
        origin,
    };
    let bytes = match set.read(path) {
        Ok(bytes) => bytes,
        Err(_) if !set.is_exact => return None,
        Err(error) => {
            let outcome = Err(Unreadable::new(explain(&error)));
            return Some((row(None, Map::new(), outcome, None), BTreeSet::new()));
        }
    };
    let source = Source {
        name: file,
        bytes: &bytes,
    };
    let (format, options) = match chosen {
        Some((format, options)) => (Some(format), options),
        None if !set.is_exact && is_binary(&bytes) => (None, Map::new()),
        None => (all().find(|format| format.recognizes(&source)), Map::new()),
    };
    let Some(format) = format else {
        let outcome = Err(diagnose::unknown(&bytes));
        return set
            .is_exact
            .then(|| (row(None, options, outcome, None), BTreeSet::new()));
    };
    let near = Near::new(set, path);
    let mut outcome = format.read(&source, &Chosen::new(format.options(), &options), &near);
    if let Ok(bundle) = &mut outcome
        && format.id() == DOTENV
        && file == ".env"
    {
        name_after_folder(bundle, &set.folder_of(path));
    }
    let used = near.used();
    Some((row(Some(format), options, outcome, Some(origin)), used))
}

/// Dự án nào cũng có file tên `.env`, nên lấy tên thư mục để phân biệt.
fn name_after_folder(bundle: &mut Bundle, folder: &str) {
    if let Some(environment) = bundle
        .environments
        .first_mut()
        .filter(|_| !folder.is_empty())
    {
        environment.name = folder.to_owned();
    }
}

/// Đủ để bỏ qua ảnh và file chương trình trong thư mục mà không phải thử từng định dạng.
fn is_binary(bytes: &[u8]) -> bool {
    let is_utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    !is_utf16 && bytes[..bytes.len().min(1024)].contains(&0)
}
