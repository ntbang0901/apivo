//! Một phần tử đúng như chữ trong file, cho việc đồng bộ giữa các máy.
//!
//! Không đi qua `Doc`: bản app mới ghi thêm một trường mặc định không được làm cả workspace trông
//! như vừa bị sửa, và khóa lạ phải đi được sang máy khác.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value};

use super::{
    Change, Entry, GLOBALS, Place, Problem, StoreError, Workspace, disk,
    edit::{LAST, file_name, path_in},
    load, mock_carried, mock_files,
    naming::{EXTENSION, slug, taken},
    raw_text::{
        compose, kind_name, kind_of_content, name_in, normalized, parse_map, put_text,
        read_or_empty, read_seen, with_line, written_id,
    },
};
use crate::{Doc, Kind, tree::may_be_path_id};

/// Một file phần tử: loại đứng đầu, không có `id`, `order` và giá trị bí mật.
pub type Content = Map<String, Value>;

#[derive(Clone, Debug, PartialEq)]
pub struct Raw {
    /// `None` khi file không ghi ID, hoặc ghi ID đã có ở file khác.
    pub id: Option<String>,
    /// Loại của phần tử, suy từ chỗ đặt khi file không ghi.
    pub place: Kind,
    pub parent: Option<String>,
    pub order: i64,
    pub path: PathBuf,
    /// Trống khi file không đọc được.
    pub content: Option<Content>,
}

impl Workspace {
    pub fn raw(&self, id: &str) -> Result<Raw, StoreError> {
        let entry = self.get(id)?;
        let bytes = match entry.stamp {
            Some(_) => read_seen(&entry.path, id)?,
            None => read_or_empty(&entry.path)?,
        };
        let written = written_id(&bytes);
        let content = if entry.problem.is_some() {
            None
        } else {
            let map = parse_map(&bytes).unwrap_or_else(|| {
                // Folder không có file mô tả vẫn mang tên của thư mục.
                Map::from_iter([("name".to_owned(), entry.doc.name().into())])
            });
            let mut content = normalized(entry.kind, map);
            if entry.kind == Kind::Mock {
                let files = entry.path.parent().map(mock_carried::read);
                if let Some(files) = files.filter(|files| !files.is_empty()) {
                    content.insert(mock_carried::KEY.into(), files.into());
                }
            }
            Some(content)
        };
        Ok(Raw {
            id: written.filter(|written| written == id),
            place: entry.kind,
            parent: entry.parent.clone(),
            order: entry.order.min(LAST),
            path: entry.path.clone(),
            content,
        })
    }

    /// Tạo, ghi đè hoặc chuyển chỗ một phần tử theo đúng nội dung và thứ tự được đưa. Khác `save` ở
    /// chỗ cho đổi loại và không tự đánh số lại ai. `content` trống là chỉ chuyển chỗ, giữ nguyên
    /// chữ trong file kể cả khi file hỏng.
    pub fn put_raw(
        &mut self,
        id: &str,
        parent: Option<&str>,
        order: i64,
        content: Option<&Content>,
    ) -> Result<PathBuf, StoreError> {
        match self.entries.get(id).cloned() {
            Some(entry) => self.overwrite(&entry, parent, order, content),
            None => {
                let content = content.ok_or_else(|| StoreError::NotFound(id.to_owned()))?;
                self.create_raw(id, parent, order, content)
            }
        }
    }

    fn create_raw(
        &mut self,
        id: &str,
        parent: Option<&str>,
        order: i64,
        content: &Content,
    ) -> Result<PathBuf, StoreError> {
        let kind = kind_of_content(content)?;
        self.check_place(
            kind,
            &Place {
                parent: parent.map(str::to_owned),
                index: None,
            },
        )?;
        let home = if id == GLOBALS {
            self.root.join(GLOBALS).with_extension(EXTENSION)
        } else {
            let dir = self.children_dir(kind, parent)?;
            disk::make_dir(&dir)?;
            dir.join(file_name(name_in(content), kind, &taken(&dir)))
        };
        let path = path_in(kind, &home);
        let (yaml, files) = split(kind, content);
        if kind == Kind::Mock {
            mock_carried::write(&home, files.as_ref())?;
        }
        put_text(&path, &compose(id, order, &yaml, None)?)?;
        if id == GLOBALS {
            self.reload()?;
        } else {
            self.graft(&[(kind, home)], parent)?;
        }
        Ok(path)
    }

    fn overwrite(
        &mut self,
        entry: &Entry,
        parent: Option<&str>,
        order: i64,
        content: Option<&Content>,
    ) -> Result<PathBuf, StoreError> {
        let kind = match content {
            Some(content) => kind_of_content(content)?,
            None => entry.kind,
        };
        let same_shelf = kind == entry.kind || (kind.is_item() && entry.kind.is_item());
        if !same_shelf {
            return Err(StoreError::Refused(
                "the type of this item cannot be changed".into(),
            ));
        }
        self.check_place(
            kind,
            &Place {
                parent: parent.map(str::to_owned),
                index: None,
            },
        )?;
        let inside = |target: &str| self.lineage(target).iter().any(|up| up.id == entry.id);
        if parent.is_some_and(inside) {
            return Err(StoreError::Refused(
                "a folder cannot be moved into itself".into(),
            ));
        }
        let home = entry.home().to_owned();
        let split = content.map(|content| split(kind, content));
        let files = split.as_ref().map(|(_, files)| files.as_ref());
        let content = split.as_ref().map(|(yaml, _)| yaml);
        if let Some(files) = files
            && kind == Kind::Mock
        {
            mock_carried::check(&home, files)?;
        }
        let target = if entry.id == GLOBALS {
            home.clone()
        } else {
            let dir = self.children_dir(kind, parent)?;
            let name = content.map_or_else(|| entry.doc.name(), name_in);
            if home.parent() == Some(dir.as_path()) && slug(name) == slug(entry.doc.name()) {
                home.clone()
            } else {
                disk::make_dir(&dir)?;
                dir.join(file_name(name, kind, &taken(&dir)))
            }
        };
        let moved = target != home;
        if moved && home.exists() {
            disk::relocate(&home, &target)?;
        }
        let path = if moved {
            path_in(kind, &target)
        } else {
            entry.path.clone()
        };
        // Code ghi trước `mock.yaml`, để dừng giữa chừng không mất code.
        if let Some(files) = files
            && kind == Kind::Mock
        {
            mock_carried::write(&target, files)?;
        }
        let old = read_or_empty(&path)?;
        let old = String::from_utf8_lossy(&old);
        let current = parse_map(old.as_bytes()).map(|map| normalized(kind, map));
        let text = match content {
            // Chỉ đổi chỗ thì sửa đúng dòng thứ tự, giữ chú thích và cách trình bày.
            Some(content) if entry.problem.is_none() && current.as_ref() == Some(content) => {
                with_line(&old, "order", &order.to_string())
                    .map_or_else(|| compose(&entry.id, order, content, Some(&old)), Ok)?
            }
            Some(content) => compose(&entry.id, order, content, Some(&old))?,
            None if entry.problem.is_none() => {
                with_line(&old, "order", &order.to_string()).unwrap_or_else(|| old.clone().into())
            }
            None => old.clone().into(),
        };
        if text != old {
            put_text(&path, &text)?;
        }
        if moved && entry.kind.is_group() {
            self.reload()?;
        } else {
            self.refresh(entry, &path, parent)?;
        }
        Ok(path)
    }

    /// Đọc lại đúng một file vừa ghi. Đọc cả workspace sau mỗi phần tử nhận về thì tải một
    /// workspace lớn mất hàng phút.
    fn refresh(
        &mut self,
        old: &Entry,
        path: &Path,
        parent: Option<&str>,
    ) -> Result<(), StoreError> {
        let mut fresh = load::read_file(old.kind, path)?;
        fresh.id.clone_from(&old.id);
        fresh.parent = parent.map(str::to_owned);
        fresh.children.clone_from(&old.children);
        let kind = fresh.kind;
        self.entries.insert(old.id.clone(), fresh);
        if old.id != GLOBALS {
            let mut before = self.siblings(old.parent.as_deref(), old.kind).to_vec();
            before.retain(|id| *id != old.id);
            self.arrange(old.parent.as_deref(), old.kind, before);
            let mut after = self.siblings(parent, kind).to_vec();
            after.push(old.id.clone());
            self.arrange(parent, kind, after);
        }
        self.unseen.add(&Change {
            changed: vec![old.id.clone()],
            moved: old.parent.as_deref() != parent,
            ..Change::default()
        });
        Ok(())
    }

    /// File chưa ghi ID, hoặc ghi ID trùng với file khác, thì ghi ID đang dùng vào, để đổi tên file
    /// không biến nó thành một phần tử khác. Trả về số file đã ghi.
    pub fn write_missing_ids(&mut self) -> Result<usize, StoreError> {
        // ID suy từ đường dẫn chỉ có khi file không tự khai được ID của mình.
        let suspects: Vec<Entry> = (self.entries.values())
            .filter(|entry| entry.id != GLOBALS && entry.problem.is_none())
            .filter(|entry| may_be_path_id(&entry.id))
            .filter(|entry| entry.id == crate::id_from(&self.relative(&entry.path)))
            .cloned()
            .collect();
        let mut written = 0;
        for entry in suspects {
            let bytes = read_or_empty(&entry.path)?;
            if written_id(&bytes).is_some_and(|id| id == entry.id) {
                continue;
            }
            let text = if bytes.is_empty() {
                // Mock không có file mô tả thì chỉ là một thư mục lạ.
                if !entry.kind.is_group() {
                    continue;
                }
                let content = Map::from_iter([
                    ("kind".to_owned(), kind_name(entry.kind).into()),
                    ("name".to_owned(), entry.doc.name().into()),
                ]);
                compose(&entry.id, entry.order.min(LAST), &content, None)?
            } else {
                let old = String::from_utf8_lossy(&bytes);
                match with_line(&old, "id", &entry.id) {
                    Some(text) => text,
                    None => continue,
                }
            };
            put_text(&entry.path, &text)?;
            written += 1;
        }
        if written > 0 {
            self.reload()?;
        }
        Ok(written + self.write_missing_monitor_ids()?)
    }

    fn relative(&self, path: &Path) -> String {
        load::relative(&self.root, path).into_owned()
    }
}

/// Tách phần ghi vào file mô tả khỏi những file đi kèm của mock.
fn split(kind: Kind, content: &Content) -> (Content, Option<Value>) {
    let mut yaml = content.clone();
    let files = (kind == Kind::Mock)
        .then(|| yaml.shift_remove(mock_carried::KEY))
        .flatten();
    (yaml, files)
}

/// Nội dung mà [`Workspace::raw`] đọc được sau khi `doc` được ghi xuống file.
pub fn content_of(doc: &Doc) -> Result<Content, StoreError> {
    let text = disk::encode("x", 0, doc)?;
    let map = parse_map(text.as_bytes()).unwrap_or_default();
    let mut content = normalized(doc.kind(), map);
    let files: Map<String, Value> = (mock_files::texts(doc)?.into_iter())
        .map(|(path, code)| (path.to_string_lossy().into_owned(), code.into()))
        .collect();
    if !files.is_empty() {
        content.insert(mock_carried::KEY.into(), files.into());
    }
    Ok(content)
}

/// Nội dung dạng YAML như người dùng đọc trong file, không có dòng loại.
pub fn content_yaml(content: &Content) -> Result<String, StoreError> {
    let mut rest = content.clone();
    rest.shift_remove("kind");
    disk::to_yaml(&rest)
}

/// Đọc chữ người dùng sửa từ [`content_yaml`]. Phần tử của app được kiểm như khi đọc file, mà
/// khóa lạ vẫn giữ.
pub fn content_from_yaml(kind: &str, text: &str) -> Result<Content, StoreError> {
    let refused = |problem: Problem| {
        // Most messages name their place already. The rest only carry the line beside them.
        let is_placed = problem.message.contains("line ");
        StoreError::Refused(match problem.line {
            Some(line) if !is_placed => format!("line {line}: {}", problem.message),
            _ => problem.message,
        })
    };
    let mut map: Content = disk::parse(text).map_err(refused)?;
    map.shift_remove("kind");
    if let Ok(known) = serde_json::from_value::<Kind>(kind.into()) {
        // The kind goes last, so a line named in an error is the line the user sees.
        let mut whole = map.clone();
        whole.insert("kind".to_owned(), kind.into());
        disk::decode(known, disk::to_yaml(&whole)?.as_bytes()).map_err(refused)?;
    }
    let mut content = Map::from_iter([("kind".to_owned(), kind.into())]);
    content.extend(map);
    Ok(content)
}

/// Đợi những file này nằm thật trên đĩa.
pub fn settle_files(paths: &[PathBuf]) -> Result<(), StoreError> {
    for path in paths {
        let Ok(file) = fs::File::open(path) else {
            continue;
        };
        rustix::fs::fsync(&file).map_err(|error| disk::at(path)(error.into()))?;
    }
    // Trên macOS chỉ `sync_all` mới ép ổ đĩa ghi thật, và một lần là đủ cho mọi file.
    match paths.iter().rev().find(|path| path.exists()) {
        Some(last) => disk::flush(last),
        None => Ok(()),
    }
}
