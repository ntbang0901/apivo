//! Requests that follow another request.
//!
//! A linked request's file only holds the parts written there. The rest is filled in on read, so
//! everything outside this crate always sees a complete request.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use super::{Entry, StoreError, Workspace, disk};
use crate::{Doc, LinkDoc, RequestDoc, Tree};

/// New content of the items about to be written in the same go, by ID.
pub(super) type Batch<'a> = HashMap<&'a str, &'a Doc>;

/// Sits next to the item in the trash, so links can be restored too.
const BONDS: &str = "links.json";

/// Links cut when an item was deleted.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Bonds {
    /// A deleted linked request whose original is outside: its full content, in case the original
    /// is lost as well.
    inside: BTreeMap<String, RequestDoc>,
    /// A remaining linked request that was detached because its original was deleted.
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
        // Without this file only the link is lost, no text.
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

/// Fills the original's content into every linked request just read.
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

/// `trail` is the ones waiting to be filled; meeting one of them again means they follow each other
/// in a loop.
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
    // Following each other in a loop still borrows the other's own parts, so the text in them does
    // not disappear.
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

/// Prepares trees about to be added together: a linked request whose original is neither among them
/// nor in `entries` is detached into a normal request.
pub(super) fn adopt_links(trees: Vec<Tree>, entries: &HashMap<String, Entry>) -> Vec<Tree> {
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
    trees.map(|tree| adopt(tree, &inside, entries)).collect()
}

fn adopt(
    tree: Tree,
    inside: &HashMap<String, RequestDoc>,
    entries: &HashMap<String, Entry>,
) -> Tree {
    let mut doc = tree.doc;
    if let Some(link) = link_of(&doc)
        && let Doc::Request(own) = doc.as_ref()
    {
        let mut own = own.clone();
        let known = entries.get(&link.to).and_then(request_of);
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
        children: children
            .map(|child| adopt(child, inside, entries))
            .collect(),
    }
}

impl Workspace {
    /// The part that will be in the file when `doc` is saved to `id` along with `batch`. `is_fresh`
    /// means the user saw the latest original, so differences from it are their edits.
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
                "two requests cannot follow each other, that would make a loop".into(),
            ));
        }
        match self.entries.get(&link.to).and_then(request_of) {
            Some(origin) => {
                // When the original is being written too, parts matching its new content still
                // follow it.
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

    /// The full content of a request after writing `batch`. `None` means this write does not touch
    /// it.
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

    /// A linked request that lost its original borrows the file name as its name, which is not a
    /// name the user gave.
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

    /// `id` is `target` itself, or follows it through others.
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

    /// Makes a linked request follow another original. Its own parts stay.
    pub fn relink(&mut self, id: &str, to: &str) -> Result<(), StoreError> {
        let origin = self.get(to)?;
        if request_of(origin).is_none() {
            return Err(StoreError::Refused(
                "a request can only follow another request".into(),
            ));
        }
        let entry = self.get(id)?.clone();
        let Doc::Request(raw) = entry.raw.as_ref() else {
            return Err(StoreError::Refused(
                "only a request can follow another request".into(),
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
                "two requests cannot follow each other, that would make a loop".into(),
            ));
        }
        self.check_unchanged(&entry, None)?;
        self.write_raw(&entry, &Doc::Request(raw))?;
        self.reload()?;
        Ok(())
    }

    /// Linked requests outside `gone` that follow a request inside it.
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

    /// Writes the full content into a linked request's file; from then on it follows nothing.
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

    /// Reconnects after an item comes back from the trash. One edited in the meantime is left
    /// alone.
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

    /// Uses the stored content for linked requests that cannot see their original.
    pub(super) fn show_kept(&mut self, bonds: Bonds) {
        for (id, full) in bonds.inside {
            if let Some(entry) = self.entries.get_mut(&id) {
                entry.doc = Arc::new(Doc::Request(Box::new(full)));
                entry.lost_origin = false;
            }
        }
    }
}
