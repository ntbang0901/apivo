//! Request theo một request khác.
//!
//! File của bản liên kết chỉ giữ phần viết riêng. Phần còn lại được ghép vào ngay khi đọc, nên mọi
//! nơi ngoài crate này luôn thấy request đầy đủ.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use super::{Entry, StoreError, Workspace, disk};
use crate::{Doc, LinkDoc, RequestDoc, Tree};

/// Nội dung mới của những phần tử sắp được ghi cùng một lượt, theo ID.
pub(super) type Batch<'a> = HashMap<&'a str, &'a Doc>;

/// Nằm cạnh phần tử trong thùng rác, để khôi phục được cả các mối liên kết.
const BONDS: &str = "links.json";

/// Các mối liên kết bị cắt khi xóa một phần tử.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Bonds {
    /// Bản liên kết bị xóa mà bản gốc còn ở ngoài: nội dung đủ mọi phần, phòng khi bản gốc cũng mất.
    inside: BTreeMap<String, RequestDoc>,
    /// Bản liên kết còn lại đã được tách ra, vì bản gốc bị xóa.
    outside: BTreeMap<String, LinkDoc>,
}

impl Bonds {
    pub fn is_empty(&self) -> bool {
        self.inside.is_empty() && self.outside.is_empty()
    }

    pub fn write(&self, removed: &Path) -> Result<(), StoreError> {
        if self.is_empty() {
            return Ok(());
        }
        let text = serde_json::to_string(self).map_err(disk::unwritable)?;
        disk::write(&bonds_path(removed), &text)
    }

    pub fn read(removed: &Path) -> Self {
        // Thiếu file này thì chỉ mất mối liên kết, không mất chữ nào.
        disk::read(&bonds_path(removed))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
}

fn bonds_path(removed: &Path) -> PathBuf {
    removed.with_file_name(BONDS)
}

pub(super) fn link_of(doc: &Doc) -> Option<&LinkDoc> {
    match doc {
        Doc::Request(doc) => doc.link.as_ref(),
        _ => None,
    }
}

fn request_of(entry: &Entry) -> Option<&RequestDoc> {
    match entry.doc.as_ref() {
        Doc::Request(doc) if entry.problem.is_none() => Some(doc),
        _ => None,
    }
}

/// Ghép nội dung bản gốc vào mọi bản liên kết vừa đọc.
pub(super) fn join(entries: &mut HashMap<String, Entry>) {
    let mut linked: Vec<String> = entries
        .values()
        .filter(|entry| link_of(&entry.raw).is_some())
        .map(|entry| entry.id.clone())
        .collect();
    linked.sort();
    let mut done = HashSet::new();
    for id in linked {
        join_one(&id, entries, &mut vec![], &mut done);
    }
}

/// `trail` là những bản đang chờ ghép; gặp lại một bản trong đó nghĩa là chúng theo nhau thành vòng.
fn join_one(
    id: &str,
    entries: &mut HashMap<String, Entry>,
    trail: &mut Vec<String>,
    done: &mut HashSet<String>,
) {
    let Some(entry) = entries.get(id) else {
        return;
    };
    let raw = entry.raw.clone();
    let (Doc::Request(own), Some(link)) = (raw.as_ref(), link_of(&raw)) else {
        return;
    };
    if done.contains(id) {
        return;
    }
    trail.push(id.to_owned());
    let is_loop = trail.contains(&link.to);
    if !is_loop {
        join_one(&link.to, entries, trail, done);
    }
    trail.pop();
    // Theo nhau thành vòng thì vẫn mượn phần riêng của bản kia, để chữ trong đó không biến mất.
    let origin = entries
        .get(&link.to)
        .and_then(|origin| Some((request_of(origin)?.clone(), origin.revision.clone())));
    let Some(entry) = entries.get_mut(id) else {
        return;
    };
    done.insert(id.to_owned());
    entry.lost_origin = is_loop || origin.is_none();
    let full = match origin {
        Some((origin, revision)) => {
            entry.revision = format!("{}.{revision}", entry.file);
            own.over(&origin)
        }
        None => {
            let mut own = RequestDoc::clone(own);
            if own.name.is_empty() {
                let stem = entry.path.file_stem().unwrap_or_default();
                own.name = stem.to_string_lossy().into_owned();
            }
            own
        }
    };
    entry.doc = Arc::new(Doc::Request(Box::new(full)));
}

impl Workspace {
    /// Phần sẽ nằm trong file khi lưu `doc` vào `id` cùng lúc với `batch`. `is_fresh` là người dùng
    /// đã thấy bản gốc mới nhất, nên chỗ khác với nó là do họ sửa.
    pub(super) fn own_part(
        &self,
        id: &str,
        doc: Doc,
        is_fresh: bool,
        batch: &Batch<'_>,
    ) -> Result<Doc, StoreError> {
        let Doc::Request(mut doc) = doc else {
            return Ok(doc);
        };
        let Some(link) = &doc.link else {
            return Ok(Doc::Request(doc));
        };
        if self.follows(&link.to, id) {
            return Err(StoreError::Refused(
                "hai request không theo nhau được, vì sẽ thành một vòng".into(),
            ));
        }
        match self.entries.get(&link.to).and_then(request_of) {
            Some(origin) => {
                // Bản gốc cũng đang được ghi thì chỗ giống nội dung mới của nó vẫn là đi theo nó.
                let next = self.after(&link.to, batch, &mut vec![]);
                let origins: Vec<&RequestDoc> = next.iter().chain([origin]).collect();
                if is_fresh {
                    doc.claim_differences(&origins);
                }
                doc.drop_shared_extra(&origins);
            }
            None => {
                doc.claim_differences(&[&RequestDoc::default()]);
                self.unname(id, &mut doc);
            }
        }
        Ok(Doc::Request(doc))
    }

    /// Nội dung đủ mọi phần của một request sau khi ghi `batch`. `None` là lần ghi này không đụng tới.
    fn after(&self, id: &str, batch: &Batch<'_>, trail: &mut Vec<String>) -> Option<RequestDoc> {
        if batch.is_empty() || trail.iter().any(|seen| seen == id) {
            return None;
        }
        if let Some(Doc::Request(doc)) = batch.get(id) {
            return Some(RequestDoc::clone(doc));
        }
        trail.push(id.to_owned());
        let raw = &self.entries.get(id)?.raw;
        let origin = self.after(&link_of(raw)?.to, batch, trail)?;
        match raw.as_ref() {
            Doc::Request(own) => Some(own.over(&origin)),
            _ => None,
        }
    }

    /// Bản liên kết mất gốc đang mượn tên file làm tên, đó không phải tên người dùng đặt.
    fn unname(&self, id: &str, doc: &mut RequestDoc) {
        let Some(entry) = self.entries.get(id) else {
            return;
        };
        let is_named =
            link_of(&entry.raw).is_some_and(|link| link.own.contains(&crate::LinkPart::Name));
        if let Some(link) = &mut doc.link
            && !is_named
            && entry.doc.name() == doc.name
        {
            link.own.retain(|part| *part != crate::LinkPart::Name);
        }
    }

    /// `id` là chính `target`, hoặc theo nó qua các bản trung gian.
    fn follows(&self, id: &str, target: &str) -> bool {
        let mut seen = HashSet::new();
        let mut next = Some(id.to_owned());
        while let Some(id) = next {
            if id == target {
                return true;
            }
            if !seen.insert(id.clone()) {
                return false;
            }
            next = self
                .entries
                .get(&id)
                .and_then(|entry| link_of(&entry.raw))
                .map(|link| link.to.clone());
        }
        false
    }

    /// Cho một bản liên kết theo bản gốc khác. Phần viết riêng giữ nguyên.
    pub fn relink(&mut self, id: &str, to: &str) -> Result<(), StoreError> {
        let origin = self.get(to)?;
        if request_of(origin).is_none() {
            return Err(StoreError::Refused("chỉ theo được một request khác".into()));
        }
        let entry = self.get(id)?.clone();
        let Doc::Request(raw) = entry.raw.as_ref() else {
            return Err(StoreError::Refused(
                "chỉ request mới theo được request khác".into(),
            ));
        };
        let mut raw = raw.clone();
        let own = raw.link.take().map(|link| link.own).unwrap_or_default();
        raw.link = Some(LinkDoc {
            to: to.to_owned(),
            own,
        });
        if self.follows(to, id) {
            return Err(StoreError::Refused(
                "hai request không theo nhau được, vì sẽ thành một vòng".into(),
            ));
        }
        self.check_unchanged(&entry, None)?;
        self.write_raw(&entry, &Doc::Request(raw))?;
        self.reload()?;
        Ok(())
    }

    /// Chuẩn bị những cây sắp được thêm cùng lúc: bản gốc không nằm trong số đó và cũng không có ở
    /// đây thì bản liên kết tách ra thành request thường.
    pub(super) fn adopt_links(&self, trees: Vec<Tree>) -> Vec<Tree> {
        let mut wanted = HashSet::new();
        for tree in &trees {
            tree.visit(&mut |one| wanted.extend(link_of(&one.doc).map(|link| link.to.clone())));
        }
        if wanted.is_empty() {
            return trees;
        }
        let mut inside = HashMap::new();
        for tree in &trees {
            tree.visit(&mut |one| {
                if let Doc::Request(doc) = one.doc.as_ref()
                    && wanted.contains(&one.id)
                {
                    inside.insert(one.id.clone(), RequestDoc::clone(doc));
                }
            });
        }
        let trees = trees.into_iter();
        trees.map(|tree| self.adopt(tree, &inside)).collect()
    }

    fn adopt(&self, tree: Tree, inside: &HashMap<String, RequestDoc>) -> Tree {
        let mut doc = tree.doc;
        if let Some(link) = link_of(&doc)
            && let Doc::Request(own) = doc.as_ref()
        {
            let mut own = own.clone();
            let known = self.entries.get(&link.to).and_then(request_of);
            match inside.get(&link.to).or(known) {
                Some(origin) => {
                    own.claim_differences(&[origin]);
                    own.drop_shared_extra(&[origin]);
                }
                None => own.link = None,
            }
            doc = Arc::new(Doc::Request(own));
        }
        let children = tree.children.into_iter();
        Tree {
            id: tree.id,
            doc,
            children: children.map(|child| self.adopt(child, inside)).collect(),
        }
    }

    /// Các bản liên kết nằm ngoài `gone` mà đang theo một request trong đó.
    pub(super) fn copies_outside(&self, gone: &HashSet<String>) -> Vec<Entry> {
        let follows = |entry: &&Entry| {
            !gone.contains(&entry.id)
                && link_of(&entry.raw).is_some_and(|link| gone.contains(&link.to))
        };
        let mut copies: Vec<Entry> = self.entries.values().filter(follows).cloned().collect();
        copies.sort_by(|a, b| a.path.cmp(&b.path));
        copies
    }

    pub(super) fn bonds(&self, gone: &HashSet<String>, copies: &[Entry]) -> Bonds {
        let mut bonds = Bonds::default();
        for id in gone {
            let Some(entry) = self.entries.get(id) else {
                continue;
            };
            if let (Some(link), Some(doc)) = (link_of(&entry.raw), request_of(entry))
                && !gone.contains(&link.to)
                && !entry.lost_origin
            {
                bonds.inside.insert(id.clone(), doc.clone());
            }
        }
        for copy in copies {
            if let Some(link) = link_of(&copy.raw) {
                bonds.outside.insert(copy.id.clone(), link.clone());
            }
        }
        bonds
    }

    /// Ghi đủ nội dung vào file của một bản liên kết, từ đó nó không theo ai nữa.
    pub(super) fn cut_loose(&self, copy: &Entry) -> Result<(), StoreError> {
        let Some(doc) = request_of(copy) else {
            return Ok(());
        };
        let doc = RequestDoc {
            link: None,
            ..doc.clone()
        };
        self.write_raw(copy, &Doc::Request(Box::new(doc)))
    }

    /// Nối lại sau khi một phần tử từ thùng rác trở về. Bản nào đã được sửa trong lúc đó thì để yên.
    pub(super) fn mend(&mut self, bonds: &Bonds) -> Result<(), StoreError> {
        for (id, full) in &bonds.inside {
            let Some(entry) = self.entries.get(id).filter(|entry| entry.lost_origin) else {
                continue;
            };
            let full = RequestDoc {
                link: None,
                ..full.clone()
            };
            self.write_raw(entry, &Doc::Request(Box::new(full)))?;
        }
        for (id, link) in &bonds.outside {
            let (Some(entry), Some(origin)) = (self.entries.get(id), self.entries.get(&link.to))
            else {
                continue;
            };
            let (Some(doc), Some(origin)) = (request_of(entry), request_of(origin)) else {
                continue;
            };
            let mut linked = RequestDoc {
                link: Some(link.clone()),
                ..doc.clone()
            };
            linked.claim_differences(&[origin]);
            if doc.link.is_none() && linked.link.as_ref() == Some(link) {
                linked.drop_shared_extra(&[origin]);
                self.write_raw(entry, &Doc::Request(Box::new(linked)))?;
            }
        }
        if !bonds.is_empty() {
            self.reload()?;
        }
        Ok(())
    }

    /// Dùng nội dung đã cất cho những bản liên kết không thấy bản gốc.
    pub(super) fn show_kept(&mut self, bonds: Bonds) {
        for (id, full) in bonds.inside {
            if let Some(entry) = self.entries.get_mut(&id) {
                entry.doc = Arc::new(Doc::Request(Box::new(full)));
                entry.lost_origin = false;
            }
        }
    }
}
