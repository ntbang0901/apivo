//! Every item of a workspace with its edited versions, to replace values everywhere.

use s1post_store::{Doc, Entry, GLOBALS, StoreError, Workspace};

use super::ScanItem;

/// An item being edited: the file version, the edited one, or both.
pub(super) struct Source {
    pub id: String,
    pub file: Option<(Doc, Doc, String)>,
    pub draft: Option<(Doc, Doc)>,
    /// The collection holding the item, `globals` when in none.
    pub home: String,
}

impl Source {
    /// The version the user sees.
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

/// Every item of the workspace, parents before children, broken files included.
pub(super) fn entries(files: &Workspace) -> Result<Vec<(String, &Entry)>, StoreError> {
    let mut waiting: Vec<String> = files.collections().to_vec();
    let roots = files.environments().iter().chain(files.datasets());
    waiting.extend(roots.chain(files.mocks()).cloned());
    if files.get(GLOBALS).is_ok() && !waiting.iter().any(|id| id == GLOBALS) {
        waiting.push(GLOBALS.to_owned());
    }
    waiting.reverse();
    let mut found = vec![];
    while let Some(id) = waiting.pop() {
        let entry = files.get(&id)?;
        waiting.extend(entry.children.iter().rev().cloned());
        found.push((id, entry));
    }
    Ok(found)
}

/// Every item of the workspace with edited versions.
pub(super) fn sources(files: &Workspace, drafts: Vec<ScanItem>) -> Result<Vec<Source>, StoreError> {
    let sound = entries(files)?.into_iter();
    let sound = sound.filter(|(_, entry)| entry.problem.is_none());
    let mut found: Vec<Source> = sound
        .map(|(id, entry)| {
            let doc = entry.doc.as_ref().clone();
            Source {
                file: Some((doc.clone(), doc, entry.revision.clone())),
                draft: None,
                home: home_of(files, &id).unwrap_or_else(|| GLOBALS.to_owned()),
                id,
            }
        })
        .collect();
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

/// Reads every replaceable field. The Tests table compares literally and substitutes nothing, so it
/// does not count.
fn read(doc: &Doc, seen: &mut impl FnMut(&str)) {
    let Ok(json) = serde_json::to_value(doc) else {
        return;
    };
    s1post_scan::walk(&json, &mut |piece| {
        if !piece.pointer.starts_with("/checks/") {
            seen(piece.text);
        }
    });
}

/// Whether any field still holds this value.
pub(super) fn mentions(doc: &Doc, value: &str) -> bool {
    let mut found = false;
    read(doc, &mut |text| found |= text.contains(value));
    found
}

/// For each value, the indexes of items mentioning it. The workspace is read once, since one move
/// may cover hundreds of values.
pub(super) fn users(sources: &[Source], values: &[&str]) -> Vec<Vec<usize>> {
    let mut found = vec![vec![]; values.len()];
    for (index, source) in sources.iter().enumerate() {
        let file = source.file.as_ref().map(|(_, now, _)| now);
        let draft = source.draft.as_ref().map(|(_, now)| now);
        for doc in file.into_iter().chain(draft) {
            read(doc, &mut |text| {
                for (value, users) in values.iter().zip(&mut found) {
                    if users.last() != Some(&index) && text.contains(value) {
                        users.push(index);
                    }
                }
            });
        }
    }
    found
}
