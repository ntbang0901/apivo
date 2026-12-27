//! Những thứ nằm cạnh cây phần tử mà cả nhóm dùng chung, đọc ghi đúng như trong file cho việc đồng
//! bộ: monitor và file định nghĩa gRPC trong `proto/`.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value};

use super::{
    Content, StoreError, Workspace, disk,
    monitor::MONITORS,
    naming::{EXTENSION, free_name, slug, taken},
    raw_text::{parse_map, put_bytes, put_text, read_or_empty, with_line, written_id},
};

/// Thư mục file định nghĩa gRPC, tính từ gốc workspace.
pub const DEFINITIONS: &str = "proto";

/// Loại ghi trong nội dung của một monitor khi nó đi giữa các máy.
pub const MONITOR_KIND: &str = "monitor";

/// `path` (tính từ gốc workspace, ngăn bằng `/`) là file định nghĩa được phép ghi. Đường dẫn có thể
/// đến từ server nên không được ra khỏi `proto/`, cũng không được là file ẩn.
pub fn is_definition_path(path: &str) -> bool {
    let mut parts = path.split('/');
    let usable = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.contains(['\\', ':'])
            && !part.chars().any(char::is_control)
    };
    let inside = parts.next() == Some(DEFINITIONS) && parts.clone().next().is_some();
    inside
        && parts.all(usable)
        && [".proto", ".protoset", ".pb"]
            .iter()
            .any(|end| path.ends_with(end))
}

/// Không đi theo link mềm: nó có thể trỏ ra ngoài workspace.
fn walk(dir: &Path, name: &str, found: &mut Vec<String>) -> Result<(), StoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(disk::at(dir)(error)),
    };
    for entry in entries {
        let entry = entry.map_err(disk::at(dir))?;
        let kind = entry.file_type().map_err(disk::at(dir))?;
        let Ok(part) = entry.file_name().into_string() else {
            continue;
        };
        let child = format!("{name}/{part}");
        if kind.is_dir() && !part.starts_with('.') {
            walk(&entry.path(), &child, found)?;
        } else if kind.is_file() && is_definition_path(&child) {
            found.push(child);
        }
    }
    Ok(())
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

impl Workspace {
    /// Đường dẫn của mọi file định nghĩa, theo thứ tự tên.
    pub fn definitions(&self) -> Result<Vec<String>, StoreError> {
        let mut found = vec![];
        let top = self.root.join(DEFINITIONS);
        if !is_link(&top) {
            walk(&top, DEFINITIONS, &mut found)?;
        }
        found.sort();
        Ok(found)
    }

    /// Chỗ trên đĩa của một file định nghĩa. Lỗi khi đường dẫn không an toàn.
    pub fn definition_file(&self, path: &str) -> Result<PathBuf, StoreError> {
        let refused = || StoreError::Refused(format!("could not write the file {path}"));
        if !is_definition_path(path) {
            return Err(refused());
        }
        let mut at = self.root.clone();
        for part in path.split('/') {
            at.push(part);
            if is_link(&at) {
                return Err(refused());
            }
        }
        Ok(at)
    }

    pub fn write_definition(&mut self, path: &str, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let target = self.definition_file(path)?;
        self.match_case(path)?;
        if let Some(dir) = target.parent() {
            disk::make_dir(dir)?;
        }
        put_bytes(&target, bytes)?;
        Ok(target)
    }

    /// Máy gửi đổi chữ hoa thường của một phần đường dẫn thì ở đây cũng đổi theo. Ổ đĩa không phân
    /// biệt hoa thường sẽ giữ tên cũ, và hai máy cứ gửi qua gửi lại tên của nhau.
    fn match_case(&self, path: &str) -> Result<(), StoreError> {
        let mut at = self.root.clone();
        for part in path.split('/') {
            let wanted = part.to_lowercase();
            let other = fs::read_dir(&at).ok().and_then(|entries| {
                let mut names =
                    entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
                let mut same = None;
                for name in &mut names {
                    if name == part {
                        return None;
                    }
                    if name.to_lowercase() == wanted {
                        same = Some(name);
                    }
                }
                same
            });
            if let Some(other) = other {
                disk::relocate(&at.join(other), &at.join(part))?;
            }
            at.push(part);
        }
        Ok(())
    }

    pub fn remove_definition(&mut self, path: &str) -> Result<(), StoreError> {
        let target = self.definition_file(path)?;
        match fs::remove_file(&target) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(disk::at(&target)(error)),
            _ => Ok(()),
        }
    }

    /// Nội dung một monitor như trong file, `None` khi file hỏng.
    pub fn raw_monitor(&self, id: &str) -> Result<Option<Content>, StoreError> {
        let entry = self.monitor(id)?;
        if entry.problem.is_some() {
            return Ok(None);
        }
        let mut map = parse_map(&read_or_empty(&entry.path)?).unwrap_or_default();
        for key in ["kind", "id"] {
            map.shift_remove(key);
        }
        let mut content = Map::from_iter([("kind".to_owned(), MONITOR_KIND.into())]);
        content.extend(map);
        content
            .entry("name")
            .or_insert_with(|| entry.doc.name.clone().into());
        Ok(Some(content))
    }

    /// Tạo hoặc ghi đè một monitor theo đúng nội dung được đưa, giữ ID.
    pub fn put_raw_monitor(&mut self, id: &str, content: &Content) -> Result<PathBuf, StoreError> {
        let mut map = Map::from_iter([("id".to_owned(), Value::String(id.to_owned()))]);
        let mut rest = content.clone();
        rest.shift_remove("kind");
        rest.shift_remove("id");
        map.extend(rest);
        let text = disk::to_yaml(&map)?;
        let name = content.get("name").and_then(Value::as_str);
        let name = name.unwrap_or_default();
        let dir = self.root.join(MONITORS);
        let old = self.monitor(id).ok().map(|entry| {
            let renamed = slug(name) != slug(&entry.doc.name);
            (entry.path.clone(), renamed)
        });
        let path = match old {
            Some((path, false)) => path,
            old => {
                disk::make_dir(&dir)?;
                let fresh = dir
                    .join(free_name(name, &taken(&dir)))
                    .with_extension(EXTENSION);
                if let Some((path, _)) = old {
                    disk::relocate(&path, &fresh)?;
                }
                fresh
            }
        };
        put_text(&path, &text)?;
        self.reload_monitors()?;
        Ok(path)
    }

    /// File monitor viết tay không có ID thì ghi ID đang dùng vào, kẻo đổi tên file là thành monitor
    /// khác ở máy kia.
    pub(super) fn write_missing_monitor_ids(&mut self) -> Result<usize, StoreError> {
        let mut written = 0;
        for entry in self.monitors().to_vec() {
            if entry.problem.is_some() {
                continue;
            }
            let bytes = read_or_empty(&entry.path)?;
            if written_id(&bytes).is_some_and(|id| id == entry.id) {
                continue;
            }
            if let Some(text) = with_line(&String::from_utf8_lossy(&bytes), "id", &entry.id) {
                put_text(&entry.path, &text)?;
                written += 1;
            }
        }
        if written > 0 {
            self.reload_monitors()?;
        }
        Ok(written)
    }
}
