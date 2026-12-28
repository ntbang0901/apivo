//! Items to search: the edited version if any, otherwise the file's.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use s1post_store::{Doc, GLOBALS, StoreError, Workspace};

use super::{
    SearchFilter, SearchScope,
    places::{Place, Visit, parts_of},
};

pub(super) struct Source {
    pub id: String,
    pub doc: Arc<Doc>,
    /// Names of the containing levels, collection first.
    pub path: Vec<Arc<str>>,
    pub unsaved: bool,
    /// The version on disk. `None` when there is no file yet.
    pub revision: Option<String>,
    /// This request's original is searched too, so text taken from it counts once, on the original.
    follows: bool,
}

impl Source {
    pub fn visit(&self, visit: Visit<'_>) {
        let copy = match self.doc.as_ref() {
            Doc::Request(doc) if self.follows => Some(doc),
            _ => None,
        };
        parts_of(&self.doc).visit(&mut |piece| {
            // Names of global variables the app sets; users cannot see or rename them.
            let is_fixed = self.id == GLOBALS && piece.place == Place::Name;
            let is_elsewhere = copy.is_some_and(|doc| !doc.owns(piece.at.field()));
            if !is_fixed && !is_elsewhere {
                visit(piece);
            }
        });
    }

    fn origin(&self) -> Option<&str> {
        match self.doc.as_ref() {
            Doc::Request(doc) => doc.link.as_ref().map(|link| link.to.as_str()),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Sources {
    /// Items passing the filter, in tree order.
    pub list: Vec<Source>,
    /// IDs of items with broken files, whose contents are unknown.
    pub unread: Vec<String>,
}

pub(super) fn sources(files: &Workspace, scope: &SearchScope) -> Result<Sources, StoreError> {
    let drafts: HashMap<&str, &Doc> = scope
        .drafts
        .iter()
        .map(|draft| (draft.id.as_str(), &draft.doc))
        .collect();
    let mut found = Sources::default();
    let mut seen = HashSet::new();
    let mut collect = |id: &str, path: &[Arc<str>], inside: bool| -> Option<Arc<str>> {
        let entry = files.get(id).ok()?;
        if entry.problem.is_some() && !drafts.contains_key(id) {
            if inside {
                found.unread.push(id.to_owned());
            }
            // A broken folder may still hold readable items.
            return Some(entry.doc.name().into());
        }
        let draft = drafts.get(id);
        let doc = draft.map_or_else(|| entry.doc.clone(), |doc| Arc::new((*doc).clone()));
        let name: Arc<str> = doc.name().into();
        seen.insert(id.to_owned());
        if inside && scope.filter.allows(&doc) {
            found.list.push(Source {
                id: id.to_owned(),
                doc,
                path: path.to_vec(),
                unsaved: draft.is_some(),
                revision: Some(entry.revision.clone()),
                follows: false,
            });
        }
        Some(name)
    };
    let within = scope.filter.within.as_deref();
    let mut waiting: Vec<(String, Vec<Arc<str>>, bool)> = vec![];
    let roots = (files.collections().iter())
        .chain(files.environments())
        .chain(files.datasets())
        .chain(files.mocks());
    let roots: Vec<&String> = roots.collect();
    waiting.extend(
        roots
            .into_iter()
            .rev()
            .map(|id| (id.clone(), vec![], within.is_none())),
    );
    let mut places: HashMap<String, (Vec<Arc<str>>, bool)> = HashMap::new();
    while let Some((id, path, inside)) = waiting.pop() {
        let inside = inside || within == Some(id.as_str());
        let Some(name) = collect(&id, &path, inside) else {
            continue;
        };
        let mut below = path;
        below.push(name);
        for child in files.get(&id)?.children.iter().rev() {
            waiting.push((child.clone(), below.clone(), inside));
        }
        places.insert(id, (below, inside));
    }
    if files.get(GLOBALS).is_ok() && !files.environments().iter().any(|id| id == GLOBALS) {
        collect(GLOBALS, &[], within.is_none());
    }
    for draft in &scope.drafts {
        if seen.contains(&draft.id) {
            continue;
        }
        let place = draft.parent.as_ref().and_then(|parent| places.get(parent));
        let (path, inside) = place.cloned().unwrap_or((vec![], within.is_none()));
        if inside && scope.filter.allows(&draft.doc) {
            found.list.push(Source {
                id: draft.id.clone(),
                doc: Arc::new(draft.doc.clone()),
                path,
                unsaved: true,
                revision: None,
                follows: false,
            });
        }
    }
    let listed: HashSet<String> = found.list.iter().map(|one| one.id.clone()).collect();
    for source in &mut found.list {
        source.follows = source.origin().is_some_and(|id| listed.contains(id));
    }
    Ok(found)
}

impl SearchFilter {
    fn allows(&self, doc: &Doc) -> bool {
        let method = match doc {
            Doc::Request(doc) => Some(&doc.method),
            _ => None,
        };
        (self.methods.is_empty() || method.is_some_and(|method| self.methods.contains(method)))
            && (self.tags.is_empty() || doc.tags().iter().any(|tag| self.tags.contains(tag)))
    }
}
