use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
};

use s1post_store::{Doc, Save, new_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{EditedDoc, conflict, move_value};
use crate::{ApiError, AppEvent, ctx::Ctx, space::lock};

/// Số lần đổi tên gần nhất còn hoàn tác được.
const KEEP: usize = 20;

/// Những lần đổi tên vừa làm. Chỉ nằm trong bộ nhớ của phần ruột, vì có giá trị riêng của máy.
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
    /// Bản đã ghi khi đổi tên, để biết sau đó có ai sửa tiếp không.
    revision: String,
}

#[derive(Clone)]
struct OldValue {
    scope: String,
    name: String,
    before: String,
    after: String,
}

#[derive(Clone)]
pub(super) struct Undo {
    scopes: Vec<String>,
    from: String,
    to: String,
    files: Vec<OldFile>,
    drafts: HashMap<String, (Doc, Doc)>,
    values: Vec<OldValue>,
}

/// Bản đang sửa sau khi hoàn tác.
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

    pub fn value(&mut self, scope: String, name: String, before: String, after: String) {
        self.values.push(OldValue {
            scope,
            name,
            before,
            after,
        });
    }

    pub fn uses_local(&self) -> usize {
        self.values.len()
    }

    pub fn names(&self) -> (&str, &str) {
        (&self.from, &self.to)
    }

    /// `edited` là những bản đang sửa trong app.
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
        let space = ctx.space()?.id.clone();
        for old in &self.values {
            let now = ctx.db().local_value(&space, &old.scope, &old.name)?;
            if now == Some(Some(Value::from(old.after.as_str()))) {
                let before = Value::from(old.before.as_str());
                ctx.db()
                    .set_local_value(&space, &old.scope, &old.name, Some(&before))?;
            }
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
        .ok_or_else(|| ApiError::not_found("lần đổi tên này không còn hoàn tác được"))?;
    let edited = params.drafts.into_iter().map(|one| (one.id, one.doc));
    let restored = undo.restore(&ctx, &edited.collect()).await?;
    space.renames.drop(&params.undo);
    Ok(restored)
}
