use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
};

use s1post_store::{Doc, Save, new_id};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    EditedDoc, conflict,
    values::{Mention, move_value},
};
use crate::{ApiError, AppEvent, ctx::Ctx, space::lock};

/// Recent renames that can still be undone.
const KEEP: usize = 20;

/// Recent renames. Only in the core's memory, since they hold local values.
#[derive(Default)]
pub(crate) struct Renames(Mutex<VecDeque<(String, Undo)>>);

impl Renames {
    pub(super) fn keep(&self, undo: Undo) -> String {
        let id = new_id();
        let mut list = lock(&self.0);
        list.push_back((id.clone(), undo));
        if list.len() > KEEP {
            list.pop_front();
        }
        id
    }

    fn get(&self, id: &str) -> Option<Undo> {
        let list = lock(&self.0);
        list.iter()
            .find(|(own, _)| own == id)
            .map(|(_, undo)| undo.clone())
    }

    fn drop(&self, id: &str) {
        lock(&self.0).retain(|(own, _)| own != id);
    }
}

#[derive(Clone)]
struct OldFile {
    id: String,
    doc: Doc,
    /// The version written by the rename, to know whether someone edited since.
    revision: String,
}

#[derive(Clone)]
pub(super) struct Undo {
    scopes: Vec<String>,
    from: String,
    to: String,
    files: Vec<OldFile>,
    drafts: HashMap<String, (Doc, Doc)>,
    /// With the value after renaming.
    values: Vec<(Mention, String)>,
}

/// The edited version after undoing.
#[derive(Debug, Serialize, TS)]
pub(super) struct UndoneItem {
    id: String,
    draft: Option<Doc>,
    doc: Option<Doc>,
    revision: Option<String>,
}

impl Undo {
    pub fn new(scopes: &[String], from: &str, to: &str) -> Self {
        Self {
            scopes: scopes.to_vec(),
            from: from.to_owned(),
            to: to.to_owned(),
            files: vec![],
            drafts: HashMap::new(),
            values: vec![],
        }
    }

    pub fn file(&mut self, id: &str, doc: Doc, revision: String) {
        self.files.push(OldFile {
            id: id.to_owned(),
            doc,
            revision,
        });
    }

    pub fn draft(&mut self, id: &str, before: Doc, after: Doc) {
        self.drafts.insert(id.to_owned(), (before, after));
    }

    pub fn value(&mut self, before: Mention, after: String) {
        self.values.push((before, after));
    }

    pub fn uses_local(&self) -> usize {
        self.values.len()
    }

    pub fn names(&self) -> (&str, &str) {
        (&self.from, &self.to)
    }

    /// `edited` holds the versions being edited in the app.
    pub async fn restore(
        &self,
        ctx: &Ctx,
        edited: &HashMap<String, Doc>,
    ) -> Result<Vec<UndoneItem>, ApiError> {
        let typed = self.drafts.iter().filter(|(id, (_, after))| {
            let now = edited.get(*id);
            now.is_some_and(|now| now != after)
        });
        let typed: Vec<String> = typed.map(|(_, (doc, _))| doc.name().to_owned()).collect();
        if !typed.is_empty() {
            return Err(conflict(&typed, self));
        }
        let files = self.files.clone();
        let saved = ctx.files(move |workspace| {
            workspace.reload()?;
            let is_same = |old: &OldFile| match workspace.get(&old.id) {
                Ok(entry) => entry.problem.is_none() && entry.revision == old.revision,
                Err(_) => false,
            };
            let changed = files.iter().filter(|old| !is_same(old));
            let changed: Vec<String> = changed.map(|old| old.doc.name().to_owned()).collect();
            if !changed.is_empty() {
                return Ok(Err(changed));
            }
            let saves = files.iter().map(|old| Save {
                id: old.id.clone(),
                doc: old.doc.clone(),
                expected: Some(old.revision.clone()),
            });
            let revisions = workspace.save_all(saves.collect())?;
            Ok(Ok(files.into_iter().zip(revisions).collect::<Vec<_>>()))
        });
        let saved = saved.await?.map_err(|changed| conflict(&changed, self))?;
        for (old, after) in &self.values {
            old.swap(ctx, after, &old.value)?;
        }
        for scope in &self.scopes {
            move_value(ctx, scope, &self.to, &self.from)?;
        }
        ctx.emit(AppEvent::ValuesChanged {
            scopes: self.scopes.clone(),
        });
        let mut items: HashMap<String, UndoneItem> = HashMap::new();
        let blank = |id: &str| UndoneItem {
            id: id.to_owned(),
            draft: None,
            doc: None,
            revision: None,
        };
        for (id, (before, _)) in &self.drafts {
            let item = items.entry(id.clone()).or_insert_with(|| blank(id));
            item.draft = Some(before.clone());
        }
        for (old, revision) in saved {
            let item = items
                .entry(old.id.clone())
                .or_insert_with(|| blank(&old.id));
            item.doc = Some(old.doc);
            item.revision = Some(revision);
        }
        Ok(items.into_values().collect())
    }
}

#[derive(Deserialize, TS)]
pub(super) struct UndoRename {
    undo: String,
    drafts: Vec<EditedDoc>,
}

pub(super) async fn undo(ctx: Ctx, params: UndoRename) -> Result<Vec<UndoneItem>, ApiError> {
    let space = ctx.space()?.clone();
    let undo = space
        .renames
        .get(&params.undo)
        .ok_or_else(|| ApiError::not_found("this rename can no longer be undone"))?;
    let edited = params.drafts.into_iter().map(|one| (one.id, one.doc));
    let restored = undo.restore(&ctx, &edited.collect()).await?;
    space.renames.drop(&params.undo);
    Ok(restored)
}
