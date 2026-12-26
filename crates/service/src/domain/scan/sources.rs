//! Mọi phần tử của workspace cùng những bản đang sửa, để thay giá trị ở khắp nơi.

use s1post_store::{Doc, GLOBALS, StoreError, Workspace};

use super::ScanItem;

/// Một phần tử đang được sửa: bản trong file, bản đang sửa, hoặc cả hai.
pub(super) struct Source {
    pub id: String,
    pub file: Option<(Doc, Doc, String)>,
    pub draft: Option<(Doc, Doc)>,
    /// Collection chứa phần tử, `globals` khi nó không nằm trong collection nào.
    pub home: String,
}

impl Source {
    /// Bản người dùng đang thấy.
    pub fn shown(&self) -> Option<&Doc> {
        let draft = self.draft.as_ref().map(|(_, now)| now);
        draft.or_else(|| self.file.as_ref().map(|(_, now, _)| now))
    }

    pub fn docs(&mut self) -> impl Iterator<Item = &mut Doc> {
        let file = self.file.as_mut().map(|(_, now, _)| now);
        file.into_iter()
            .chain(self.draft.as_mut().map(|(_, now)| now))
    }
}

fn home_of(files: &Workspace, id: &str) -> Option<String> {
    let root = files.lineage(id).last()?.id.clone();
    files.collections().contains(&root).then_some(root)
}

/// Mọi phần tử của workspace cùng những bản đang sửa.
pub(super) fn sources(files: &Workspace, drafts: Vec<ScanItem>) -> Result<Vec<Source>, StoreError> {
    let mut waiting: Vec<String> = files.collections().to_vec();
    waiting.extend(files.environments().iter().cloned());
    if files.get(GLOBALS).is_ok() && !waiting.iter().any(|id| id == GLOBALS) {
        waiting.push(GLOBALS.to_owned());
    }
    waiting.reverse();
    let mut found = vec![];
    while let Some(id) = waiting.pop() {
        let entry = files.get(&id)?;
        waiting.extend(entry.children.iter().rev().cloned());
        if entry.problem.is_none() {
            let doc = entry.doc.as_ref().clone();
            found.push(Source {
                file: Some((doc.clone(), doc, entry.revision.clone())),
                draft: None,
                home: home_of(files, &id).unwrap_or_else(|| GLOBALS.to_owned()),
                id,
            });
        }
    }
    for item in drafts {
        let Some(doc) = item.doc else { continue };
        let draft = Some((doc.clone(), doc));
        match found.iter_mut().find(|source| source.id == item.id) {
            Some(source) => source.draft = draft,
            None => found.push(Source {
                file: None,
                draft,
                home: item
                    .parent
                    .and_then(|parent| home_of(files, &parent))
                    .unwrap_or_else(|| GLOBALS.to_owned()),
                id: item.id,
            }),
        }
    }
    Ok(found)
}

/// Có ô nào còn chứa giá trị này không. Bảng kiểm tra không tính vì không thay được.
pub(super) fn mentions(doc: &Doc, value: &str) -> bool {
    let Ok(json) = serde_json::to_value(doc) else {
        return false;
    };
    let mut found = false;
    s1post_scan::walk(&json, &mut |piece| {
        found |= !piece.pointer.starts_with("/checks/") && piece.text.contains(value);
    });
    found
}
