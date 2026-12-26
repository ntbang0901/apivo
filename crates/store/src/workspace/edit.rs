//! Mọi thay đổi người dùng làm từ app. Mỗi việc ghi thẳng ra đĩa rồi đọc lại chỗ vừa ghi, nên cây
//! trong bộ nhớ không lệch với file.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use super::{
    COLLECTIONS, ENVIRONMENTS, Entry, GLOBALS, Place, StoreError, Workspace, disk,
    naming::{COLLECTION_FILE, EXTENSION, FOLDER_FILE, free_name, key, slug, taken},
};
use crate::{Doc, Kind, Tree};

/// Khoảng cách giữa hai phần tử liền nhau, để chèn vào giữa mà không phải sửa các file khác.
const STEP: i64 = 1000;

/// Một phần tử đã chuyển vào thùng rác, đủ thông tin để đưa về chỗ cũ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub place: Place,
    /// File hoặc thư mục đang nằm trong thùng rác.
    pub path: PathBuf,
}

impl Workspace {
    pub fn add(&mut self, doc: Doc, place: &Place) -> Result<String, StoreError> {
        self.insert(&Tree::leaf(doc), place)
    }

    /// Thêm một phần tử cùng mọi thứ bên trong. Giữ nguyên ID, trừ ID đã có trong workspace.
    pub fn insert(&mut self, tree: &Tree, place: &Place) -> Result<String, StoreError> {
        let kind = tree.doc.kind();
        self.check_place(kind, place)?;
        let tree = self.fresh_ids(tree, &mut HashSet::new());
        let order = self.make_room(kind, place, 1, &[])?;
        let dir = self.children_dir(kind, place.parent.as_deref())?;
        disk::make_dir(&dir)?;
        let home = dir.join(file_name(&tree.doc, kind, &taken(&dir)));
        // Hỏng giữa chừng thì không để lại một nửa collection trong cây.
        let draft = disk::draft(&dir);
        if let Err(error) =
            write_tree(&tree, &draft, order).and_then(|()| disk::relocate(&draft, &home))
        {
            let _ = disk::discard(&draft);
            return Err(error);
        }
        self.graft(kind, &home, place.parent.as_deref())
            .inspect_err(|_| {
                let _ = disk::discard(&home);
            })
    }

    /// Ghi đè một phần tử. `expected` là bản mà người dùng đang sửa; bản trên đĩa khác đi thì trả về
    /// `Conflict` và không ghi gì.
    pub fn save(
        &mut self,
        id: &str,
        doc: Doc,
        expected: Option<&str>,
    ) -> Result<String, StoreError> {
        let (entry, text) = self.check_save(id, &doc, expected)?;
        let unchanged = disk::revision(text.as_bytes()) == entry.revision;
        let path = self.rename_file(&entry, doc.name())?;
        if !unchanged {
            disk::write(&path, &text)?;
        }
        self.reload()?;
        Ok(self.get(id)?.revision.clone())
    }

    /// Phần tử sẽ bị ghi đè và nội dung file mới của nó, sau khi chắc là ghi được.
    pub(super) fn check_save(
        &self,
        id: &str,
        doc: &Doc,
        expected: Option<&str>,
    ) -> Result<(Entry, String), StoreError> {
        let entry = self.get(id)?.clone();
        if entry.kind != doc.kind() {
            return Err(StoreError::Refused(
                "không đổi được loại của phần tử".into(),
            ));
        }
        if let Some(problem) = &entry.problem {
            return Err(StoreError::Broken(problem.message.clone()));
        }
        self.check_unchanged(&entry, expected)?;
        let text = disk::encode(id, entry.order_or(STEP), doc)?;
        Ok((entry, text))
    }

    /// Chuyển nhiều phần tử tới một chỗ, giữ thứ tự như trong `ids`.
    pub fn relocate(&mut self, ids: &[String], place: &Place) -> Result<(), StoreError> {
        let Some(first) = ids.first() else {
            return Ok(());
        };
        let kind = self.get(first)?.kind;
        for id in ids {
            let entry = self.get(id)?;
            self.check_place(entry.kind, place)?;
            let inside = |target: &str| self.lineage(target).iter().any(|entry| entry.id == *id);
            if place.parent.as_deref().is_some_and(inside) {
                return Err(StoreError::Refused(
                    "không chuyển được một folder vào chính nó".into(),
                ));
            }
        }
        let order = self.make_room(kind, place, ids.len(), ids)?;
        for (index, id) in ids.iter().enumerate() {
            let entry = self.get(id)?.clone();
            let dir = self.children_dir(entry.kind, place.parent.as_deref())?;
            let path = if entry.home().parent() == Some(dir.as_path()) {
                entry.path.clone()
            } else {
                let target = dir.join(file_name(&entry.doc, entry.kind, &taken(&dir)));
                disk::relocate(entry.home(), &target)?;
                entry.path_in(&target)
            };
            self.set_order(&entry, &path, order + index as i64 * STEP)?;
        }
        self.reload()?;
        Ok(())
    }

    /// Chuyển vào thùng rác, cả những file app không đọc được nằm bên trong.
    pub fn remove(&mut self, id: &str, trash: &Path) -> Result<Removed, StoreError> {
        let entry = self.get(id)?.clone();
        if id == GLOBALS {
            return Err(StoreError::Refused("không xóa được biến toàn cục".into()));
        }
        let siblings = self.siblings(entry.parent.as_deref(), entry.kind);
        let place = Place {
            index: siblings.iter().position(|sibling| sibling == id),
            parent: entry.parent.clone(),
        };
        let name = entry.home().file_name().unwrap_or_default();
        let target = trash.join(crate::new_id()).join(name);
        disk::relocate(entry.home(), &target)?;
        self.prune(id);
        Ok(Removed {
            id: entry.id.clone(),
            kind: entry.kind,
            name: entry.doc.name().to_owned(),
            place,
            path: target,
        })
    }

    /// Đưa một phần tử từ thùng rác về. Chỗ cũ không còn thì nơi gọi phải chọn chỗ khác.
    pub fn restore(&mut self, removed: &Removed, place: &Place) -> Result<String, StoreError> {
        self.check_place(removed.kind, place)?;
        let order = self.make_room(removed.kind, place, 1, &[])?;
        let dir = self.children_dir(removed.kind, place.parent.as_deref())?;
        let stem = free_name(&removed.name, &taken(&dir));
        let target = match removed.kind {
            Kind::Collection | Kind::Folder => dir.join(stem),
            Kind::Request | Kind::Environment => dir.join(stem).with_extension(EXTENSION),
        };
        disk::relocate(&removed.path, &target)?;
        let id = self.graft(removed.kind, &target, place.parent.as_deref())?;
        let entry = self.get(&id)?.clone();
        self.set_order(&entry, &entry.path, order)?;
        self.reread(&id)?;
        Ok(id)
    }

    /// Bản sao đứng ngay sau bản gốc.
    pub fn duplicate(&mut self, id: &str, name: &str) -> Result<String, StoreError> {
        let entry = self.get(id)?;
        let siblings = self.siblings(entry.parent.as_deref(), entry.kind);
        let place = Place {
            parent: entry.parent.clone(),
            index: siblings
                .iter()
                .position(|sibling| sibling == id)
                .map(|at| at + 1),
        };
        let mut copy = self.tree(id)?.with_new_ids();
        std::sync::Arc::make_mut(&mut copy.doc).set_name(name);
        self.insert(&copy, &place)
    }

    /// Giữ ID trong cây, trừ ID đã có trong workspace hoặc đã dùng ở một chỗ khác của cây.
    fn fresh_ids(&self, tree: &Tree, used: &mut HashSet<String>) -> Tree {
        let is_free =
            !tree.id.is_empty() && !self.entries.contains_key(&tree.id) && !used.contains(&tree.id);
        let id = if is_free {
            tree.id.clone()
        } else {
            crate::new_id()
        };
        used.insert(id.clone());
        let children = tree.children.iter();
        Tree {
            id,
            doc: tree.doc.clone(),
            children: children.map(|child| self.fresh_ids(child, used)).collect(),
        }
    }

    fn check_place(&self, kind: Kind, place: &Place) -> Result<(), StoreError> {
        let parent = match &place.parent {
            Some(id) => Some(self.get(id)?.kind),
            None => None,
        };
        let fits = matches!(
            (kind, parent),
            (Kind::Collection | Kind::Environment, None)
                | (
                    Kind::Folder | Kind::Request,
                    Some(Kind::Collection | Kind::Folder)
                )
        );
        if fits {
            Ok(())
        } else {
            Err(StoreError::Refused(
                match kind {
                    Kind::Collection => "collection chỉ nằm được ở cấp ngoài cùng",
                    Kind::Environment => "environment không nằm được trong collection",
                    Kind::Folder | Kind::Request => {
                        "request và folder phải nằm trong một collection"
                    }
                }
                .into(),
            ))
        }
    }

    fn check_unchanged(&self, entry: &Entry, expected: Option<&str>) -> Result<(), StoreError> {
        let on_disk = if entry.path.exists() {
            disk::revision(&disk::read(&entry.path)?)
        } else {
            disk::revision(&[])
        };
        let stale = expected.is_some_and(|expected| expected != entry.revision);
        if stale || on_disk != entry.revision {
            return Err(StoreError::Conflict {
                id: entry.id.clone(),
            });
        }
        Ok(())
    }

    /// Thư mục chứa các phần tử con của một chỗ.
    fn children_dir(&self, kind: Kind, parent: Option<&str>) -> Result<PathBuf, StoreError> {
        Ok(match parent {
            Some(id) => self.get(id)?.home().to_owned(),
            None if kind == Kind::Environment => self.root.join(ENVIRONMENTS),
            None => self.root.join(COLLECTIONS),
        })
    }

    /// Tìm khoảng trống cho `count` phần tử và trả về thứ tự của phần tử đầu tiên. Hết chỗ thì
    /// đánh số lại các phần tử cùng cấp. `moving` là những phần tử sắp rời chỗ đang đứng.
    fn make_room(
        &mut self,
        kind: Kind,
        place: &Place,
        count: usize,
        moving: &[String],
    ) -> Result<i64, StoreError> {
        let all = self.siblings(place.parent.as_deref(), kind);
        let at = place.index.unwrap_or(all.len()).min(all.len());
        // `index` tính trên danh sách người dùng đang thấy, còn các phần tử sắp chuyển thì không ở lại.
        let before = all[..at].iter().filter(|id| !moving.contains(id)).count();
        let staying: Vec<Entry> = all
            .iter()
            .filter(|id| !moving.contains(id))
            .map(|id| self.entries[id].clone())
            .collect();
        let count = count as i64;
        let previous = before.checked_sub(1).map_or(0, |at| staying[at].order);
        let next = staying.get(before).map(|entry| entry.order);
        let fits = previous < i64::MAX - (count + 1) * STEP
            && next.is_none_or(|next| next > previous && next - previous > count * STEP);
        if fits {
            return Ok(previous + STEP);
        }
        if let Some(next) = next
            && previous < i64::MAX - STEP
            && next > previous
            && count == 1
            && next - previous > 1
        {
            return Ok(previous + (next - previous).min(2 * STEP) / 2);
        }
        for (index, entry) in staying.iter().enumerate() {
            let shift = if index >= before { count } else { 0 };
            self.set_order(entry, &entry.path, (index as i64 + 1 + shift) * STEP)?;
        }
        self.reload()?;
        Ok((before as i64 + 1) * STEP)
    }

    fn set_order(&self, entry: &Entry, path: &Path, order: i64) -> Result<(), StoreError> {
        // File hỏng thì không ghi lại được. Nó đứng cuối danh sách cho tới khi được sửa.
        if entry.problem.is_some() || (entry.order == order && entry.path == path) {
            return Ok(());
        }
        disk::write(path, &disk::encode(&entry.id, order, &entry.doc)?)
    }

    /// Đổi tên file cho khớp với tên mới của phần tử. Trả về đường dẫn sau khi đổi.
    pub(super) fn rename_file(&self, entry: &Entry, name: &str) -> Result<PathBuf, StoreError> {
        let home = entry.home();
        if entry.id == GLOBALS || slug(name) == slug(entry.doc.name()) || !home.exists() {
            return Ok(entry.path.clone());
        }
        let Some(dir) = home.parent() else {
            return Ok(entry.path.clone());
        };
        let stem = free_name(name, &taken(dir));
        let target = match entry.kind {
            Kind::Collection | Kind::Folder => dir.join(stem),
            Kind::Request | Kind::Environment => dir.join(stem).with_extension(EXTENSION),
        };
        disk::relocate(home, &target)?;
        Ok(entry.path_in(&target))
    }
}

impl Entry {
    /// Thứ đại diện cho phần tử trên đĩa: thư mục của collection và folder, file của các loại khác.
    pub(super) fn home(&self) -> &Path {
        self.home_at(&self.path)
    }

    /// Như [`Entry::home`], khi file của phần tử nằm ở `path`.
    pub(super) fn home_at<'a>(&self, path: &'a Path) -> &'a Path {
        match self.kind {
            Kind::Collection | Kind::Folder => path.parent().unwrap_or(path),
            Kind::Request | Kind::Environment => path,
        }
    }

    /// File của phần tử khi `home` của nó nằm ở chỗ khác.
    fn path_in(&self, home: &Path) -> PathBuf {
        match self.kind {
            Kind::Collection => home.join(COLLECTION_FILE),
            Kind::Folder => home.join(FOLDER_FILE),
            Kind::Request | Kind::Environment => home.to_owned(),
        }
    }

    fn order_or(&self, fallback: i64) -> i64 {
        if self.order == i64::MAX {
            fallback
        } else {
            self.order
        }
    }
}

fn file_name(doc: &Doc, kind: Kind, taken: &HashSet<String>) -> PathBuf {
    let stem = free_name(doc.name(), taken);
    match kind {
        Kind::Collection | Kind::Folder => stem.into(),
        Kind::Request | Kind::Environment => format!("{stem}.{EXTENSION}").into(),
    }
}

/// Ghi một cây vào `home`, là chỗ chưa có gì.
fn write_tree(tree: &Tree, home: &Path, order: i64) -> Result<(), StoreError> {
    let text = disk::encode(&tree.id, order, &tree.doc)?;
    match tree.doc.kind() {
        Kind::Collection => disk::write(&home.join(COLLECTION_FILE), &text)?,
        Kind::Folder => disk::write(&home.join(FOLDER_FILE), &text)?,
        Kind::Request | Kind::Environment => return disk::write(home, &text),
    }
    let mut taken = taken(home);
    for (index, child) in tree.children.iter().enumerate() {
        let name = file_name(&child.doc, child.doc.kind(), &taken);
        write_tree(child, &home.join(&name), (index as i64 + 1) * STEP)?;
        taken.insert(key(&name));
    }
    Ok(())
}
