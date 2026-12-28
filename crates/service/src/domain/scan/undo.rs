//! Restores to before a move. The old versions hold values, so they only live in the core's memory.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use s1post_local::ScanPlaceRow;
use s1post_store::{Doc, Save, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::ScanItem;
use crate::{ApiError, AppEvent, ctx::Ctx};

/// The part of scanning that only lives with the app.
#[derive(Default)]
pub(crate) struct ScanState {
    undos: Mutex<HashMap<String, Undo>>,
    next: AtomicU64,
    /// Vault items still used by a workspace after a partial undo, so do not delete them.
    needed: Mutex<HashSet<String>>,
    /// Stop flags of running scans.
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl ScanState {
    pub(super) fn start(&self, job: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.jobs().insert(job.to_owned(), flag.clone());
        flag
    }

    pub(super) fn finish(&self, job: &str) {
        self.jobs().remove(job);
    }

    /// `false` when that run is gone.
    pub(super) fn stop(&self, job: &str) -> bool {
        let flag = self.jobs().get(job).cloned();
        flag.is_some_and(|flag| {
            flag.store(true, Ordering::Relaxed);
            true
        })
    }

    fn jobs(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<AtomicBool>>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn keep_undo(&self, undo: Undo) -> String {
        let token = self.next.fetch_add(1, Ordering::Relaxed).to_string();
        self.undos().insert(token.clone(), undo);
        token
    }

    fn need(&self, vault: String) {
        self.needed().insert(vault);
    }

    fn is_needed(&self, vault: &str) -> bool {
        self.needed().contains(vault)
    }

    fn needed(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.needed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn undos(&self) -> std::sync::MutexGuard<'_, HashMap<String, Undo>> {
        self.undos.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(super) struct Undo {
    workspace: String,
    /// ID, old content and written version of each changed file.
    pub files: Vec<(String, Doc, String)>,
    /// ID and edited version before and after.
    pub drafts: Vec<(String, Doc, Doc)>,
    /// Newly created secret values, by owner and name.
    pub secrets: Vec<(String, String)>,
    /// Plain local values moved to the encrypted store: owner, name, value.
    pub locals: Vec<(String, String, Value)>,
    /// Owners of variables whose values changed.
    pub scopes: BTreeSet<String>,
    /// IDs of items newly added to the vault.
    pub vault: Option<String>,
    /// IDs of existing vault items this move reused.
    pub borrowed: Option<String>,
    /// What the moved values are called in scan results.
    pub keys: Vec<String>,
    /// Places just removed from scan results.
    pub places: Vec<(String, ScanPlaceRow)>,
}

impl Undo {
    pub fn new(workspace: String) -> Self {
        Self {
            workspace,
            files: vec![],
            drafts: vec![],
            secrets: vec![],
            locals: vec![],
            scopes: BTreeSet::new(),
            vault: None,
            borrowed: None,
            keys: vec![],
            places: vec![],
        }
    }
}

#[derive(Serialize, TS)]
pub(super) struct ScanSavedDoc {
    doc: Doc,
    revision: String,
}

/// A changed item, for the UI to update the open tab.
#[derive(Serialize, TS)]
pub(super) struct ScanChange {
    pub id: String,
    pub draft: Option<Doc>,
    pub saved: Option<ScanSavedDoc>,
}

impl ScanChange {
    pub fn file(files: &Workspace, id: &str) -> Result<ScanSavedDoc, StoreError> {
        let entry = files.get(id)?;
        Ok(ScanSavedDoc {
            doc: entry.doc.as_ref().clone(),
            revision: entry.revision.clone(),
        })
    }
}

#[derive(Deserialize, TS)]
pub(super) struct UndoParams {
    /// Directory of the workspace moved from; missing means the open one.
    #[ts(optional)]
    root: Option<String>,
    token: String,
    /// Edited versions of every item that differ from the file.
    drafts: Vec<ScanItem>,
}

#[derive(Serialize, TS)]
pub(super) struct ScanUndone {
    items: Vec<ScanChange>,
    /// IDs of items edited since and left alone.
    changed: Vec<String>,
}

/// Restores items nobody edited since. While any item still uses a variable name, the moved value
/// is kept.
pub(super) async fn undo(ctx: Ctx, params: UndoParams) -> Result<ScanUndone, ApiError> {
    let ctx = ctx.at(params.root).await?;
    let gone = || ApiError::refused("this move can no longer be undone");
    let space = ctx.space()?.id.clone();
    let undo = {
        let mut undos = ctx.app.scan().undos();
        let undo = undos.remove(&params.token).ok_or_else(gone)?;
        if undo.workspace != space {
            undos.insert(params.token.clone(), undo);
            return Err(gone());
        }
        undo
    };
    let (files_before, drafts_before) = (undo.files, undo.drafts);
    let drafts = params.drafts;
    let done = ctx
        .files(move |files| revert(files, files_before, drafts_before, drafts))
        .await?;
    if done.changed.is_empty() {
        for (owner, name) in &undo.secrets {
            ctx.db().remove_secret(owner, name)?;
        }
        for (scope, name, value) in &undo.locals {
            ctx.db().set_local_value(&space, scope, name, Some(value))?;
        }
        if let Some(id) = undo.vault
            && !ctx.app.scan().is_needed(&id)
        {
            ctx.db().remove_vault_items(&[id])?;
            ctx.app.emit(None, AppEvent::VaultChanged);
        }
    } else if let Some(id) = undo.borrowed {
        ctx.app.scan().need(id);
    }
    let mut places = undo.places;
    places.retain(|(_, place)| !done.changed.contains(&place.item));
    ctx.db().restore_scan_places(&places)?;
    let scopes = undo.scopes.into_iter().collect();
    ctx.emit(AppEvent::ValuesChanged { scopes });
    ctx.emit(AppEvent::ScanChanged);
    Ok(done)
}

fn revert(
    files: &mut Workspace,
    before: Vec<(String, Doc, String)>,
    drafts: Vec<(String, Doc, Doc)>,
    now: Vec<ScanItem>,
) -> Result<ScanUndone, StoreError> {
    files.reload()?;
    let typed_since = |id: &str, after: &Doc| {
        let current = now.iter().find(|item| item.id == id);
        current
            .and_then(|item| item.doc.as_ref())
            .is_some_and(|doc| doc != after)
    };
    let mut changed = BTreeSet::new();
    for (id, _, after) in &drafts {
        if typed_since(id, after) {
            changed.insert(id.clone());
        }
    }
    let mut saves = vec![];
    for (id, doc, revision) in before {
        let is_same = files
            .get(&id)
            .is_ok_and(|entry| entry.problem.is_none() && entry.revision == revision);
        if !is_same {
            changed.insert(id);
        } else if !changed.contains(&id) {
            saves.push(Save {
                id,
                doc,
                expected: Some(revision),
            });
        }
    }
    let ids: Vec<String> = saves.iter().map(|save| save.id.clone()).collect();
    files.save_all(saves)?;
    let mut items = vec![];
    for id in &ids {
        items.push(ScanChange {
            id: id.clone(),
            draft: None,
            saved: Some(ScanChange::file(files, id)?),
        });
    }
    for (id, doc, _) in drafts {
        if changed.contains(&id) {
            continue;
        }
        match items.iter_mut().find(|item| item.id == id) {
            Some(item) => item.draft = Some(doc),
            None => items.push(ScanChange {
                id,
                draft: Some(doc),
                saved: None,
            }),
        }
    }
    Ok(ScanUndone {
        items,
        changed: changed.into_iter().collect(),
    })
}
