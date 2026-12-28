//! Renames a variable where declared and everywhere used, as one action: all or nothing.

mod reach;
mod undo;
mod values;
mod work;

use std::collections::HashMap;

use s1post_store::{Doc, Kind, Save, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx, route::Route};
use reach::{Asked, Drafts, Reach};
pub(crate) use undo::Renames;
use undo::Undo;
use values::{held_values, mentions, move_values, value_places};
use work::{VariableUse, look};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("variables.uses", uses),
        Route::new("variables.rename", rename),
        Route::new("variables.undoRename", undo::undo),
    ]
}

/// The version being edited, used instead of the file's.
#[derive(Clone, Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct EditedDoc {
    pub(super) id: String,
    pub(super) doc: Doc,
    /// Where it will be saved, when the item has no file yet.
    parent: Option<String>,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct RenameVariable {
    /// Where the variable is declared: environment, collection or `globals`.
    scope: String,
    name: String,
    /// The new name. Without it only finds uses.
    to: Option<String>,
    /// Other places with a same-named variable the user chose to rename too.
    others: Vec<String>,
    drafts: Vec<EditedDoc>,
}

#[derive(Serialize, TS)]
struct UsedItem {
    id: String,
    kind: Kind,
    name: String,
    path: Vec<String>,
    method: Option<String>,
    /// There are unsaved changes; the edited version is renamed too.
    unsaved: bool,
    uses: Vec<VariableUse>,
}

#[derive(Serialize, TS)]
struct SameName {
    scope: String,
    name: String,
    kind: Kind,
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VariableUses {
    items: Vec<UsedItem>,
    total: usize,
    /// Local values mentioning the variable. They are not in files.
    local: usize,
    /// Other places with a same-named variable sharing uses. They do not rename on their own.
    others: Vec<SameName>,
    /// Names of places being renamed that already have the new name. Then it cannot be renamed.
    taken: Vec<String>,
    /// Names of other places that already have the new name.
    clashes: Vec<String>,
    /// Names of items with scripts naming variables only at run time.
    unsure: Vec<String>,
    /// Names of items with broken files that could not be searched.
    unread: Vec<String>,
}

fn asked(params: RenameVariable) -> (Vec<String>, String, Option<String>, Drafts) {
    let mut scopes = vec![params.scope];
    scopes.extend(params.others);
    let drafts = params.drafts.into_iter();
    let drafts = drafts.map(|draft| (draft.id, (draft.doc, draft.parent)));
    (scopes, params.name, params.to, drafts.collect())
}

async fn uses(ctx: Ctx, params: RenameVariable) -> Result<VariableUses, ApiError> {
    let (scopes, name, to, drafts) = asked(params);
    let wanted = name.clone();
    let held = match &to {
        Some(to) => held_values(&ctx, &scopes, &name, to)?,
        None => vec![],
    };
    let (mut result, layers) = ctx
        .files(move |files| {
            let asked = Asked {
                scopes: &scopes,
                name: &name,
                to: to.as_deref(),
                held: &held,
                drafts: &drafts,
            };
            let reach = asked.reach(files)?;
            let layers = value_places(&reach);
            Ok((list(files, &asked, reach), layers))
        })
        .await?;
    result.local = mentions(&ctx, &layers, &wanted)?.len();
    result.total += result.local;
    Ok(result)
}

fn list(files: &Workspace, asked: &Asked<'_>, reach: Reach) -> VariableUses {
    let mut result = VariableUses {
        taken: reach.taken,
        clashes: reach.clashes,
        ..VariableUses::default()
    };
    for spot in &reach.spots {
        let draft = asked.drafts.get(&spot.id).map(|(doc, _)| doc);
        let entry = files.get(&spot.id).ok();
        if draft.is_none() && entry.is_some_and(|entry| entry.problem.is_some()) {
            result
                .unread
                .extend(entry.map(|entry| entry.doc.name().to_owned()));
            continue;
        }
        let Some(doc) = draft.or(entry.map(|entry| entry.doc.as_ref())) else {
            continue;
        };
        let found = look(doc, spot, asked.name, None, reach.scopes);
        if found.unsure {
            result.unsure.push(doc.name().to_owned());
        }
        if found.uses.is_empty() {
            continue;
        }
        result.total += found.uses.len();
        result.items.push(UsedItem {
            id: spot.id.clone(),
            kind: spot.kind,
            name: doc.name().to_owned(),
            path: spot.path.clone(),
            method: match doc {
                Doc::Request(doc) => Some(doc.method.clone()),
                _ => None,
            },
            unsaved: draft.is_some(),
            uses: found.uses,
        });
    }
    let same = reach.twins.into_iter().map(|twin| SameName {
        scope: twin.id,
        name: twin.name,
        kind: twin.kind,
    });
    result.others = same.collect();
    result
}

#[derive(Serialize, TS)]
struct SavedCopy {
    doc: Doc,
    revision: String,
}

/// A renamed item, for the UI to update the open tab.
#[derive(Serialize, TS)]
struct RenamedItem {
    id: String,
    /// The edited version after renaming. `null` when the item has nothing unsaved.
    draft: Option<Doc>,
    /// The version written to the file. `null` when the item has no file.
    saved: Option<SavedCopy>,
}

#[derive(Serialize, TS)]
struct Renamed {
    items: Vec<RenamedItem>,
    /// Places changed, not counting declarations.
    total: usize,
    /// Send back with `variables.undoRename` to undo.
    undo: String,
}

fn check(name: &str) -> Result<(), ApiError> {
    let reason = if name.trim().is_empty() {
        "the variable name is empty"
    } else if name.trim() != name {
        "a variable name cannot start or end with spaces"
    } else if name.contains(['{', '}', '|', '\n']) {
        "a variable name cannot contain { } or |"
    } else if name.starts_with(['$', '?']) {
        "a variable name cannot start with $ or ?, which mark built-in variables"
    } else {
        return Ok(());
    };
    Err(ApiError::invalid(reason))
}

/// The document before and after renaming.
struct Change {
    id: String,
    file: Option<(Doc, Doc, String)>,
    draft: Option<(Doc, Doc)>,
    uses: usize,
}

fn changes(
    files: &Workspace,
    asked: &Asked<'_>,
    to: &str,
) -> Result<(Vec<Change>, Vec<String>), ApiError> {
    let reach = asked.reach(files)?;
    if let Some(place) = reach.taken.first() {
        return Err(ApiError::refused(format!(
            "{place} already has a variable named {to}; choose another name"
        )));
    }
    let mut changes = vec![];
    for spot in &reach.spots {
        let turn = |doc: &Doc| -> Result<Option<(Doc, usize)>, ApiError> {
            let found = look(doc, spot, asked.name, Some(to), reach.scopes);
            let uses = found.uses.len();
            let after = found.apply(doc)?;
            Ok((after != *doc).then_some((after, uses)))
        };
        let entry = files.get(&spot.id).ok();
        let entry = entry.filter(|entry| entry.problem.is_none());
        let file = match entry {
            Some(entry) => turn(&entry.doc)?.map(|(after, uses)| {
                let before = entry.doc.as_ref().clone();
                ((before, after, entry.revision.clone()), uses)
            }),
            None => None,
        };
        let draft = match asked.drafts.get(&spot.id) {
            Some((doc, _)) => turn(doc)?.map(|(after, uses)| ((doc.clone(), after), uses)),
            None => None,
        };
        let uses = draft.as_ref().map(|(_, uses)| *uses);
        let uses = uses.or(file.as_ref().map(|(_, uses)| *uses));
        if let Some(uses) = uses {
            changes.push(Change {
                id: spot.id.clone(),
                file: file.map(|(file, _)| file),
                draft: draft.map(|(draft, _)| draft),
                uses,
            });
        }
    }
    Ok((changes, value_places(&reach)))
}

async fn rename(ctx: Ctx, params: RenameVariable) -> Result<Renamed, ApiError> {
    let (scopes, name, to, drafts) = asked(params);
    let to = to.ok_or_else(|| ApiError::invalid("the new name is missing"))?;
    check(&to)?;
    if to == name {
        return Err(ApiError::invalid("the new name is the same as the old one"));
    }
    let held = held_values(&ctx, &scopes, &name, &to)?;
    let (old, new, places) = (name.clone(), to.clone(), scopes.clone());
    let done = ctx.files(move |files| {
        files.reload()?;
        let asked = Asked {
            scopes: &places,
            name: &old,
            to: Some(&new),
            held: &held,
            drafts: &drafts,
        };
        let (changes, layers) = match changes(files, &asked, &new) {
            Ok(found) => found,
            Err(error) => return Ok(Err(error)),
        };
        let revisions = save(files, &changes)?;
        Ok(Ok((changes, layers, revisions)))
    });
    let (changes, layers, revisions) = done.await??;
    let mut undo = Undo::new(&scopes, &name, &to);
    let total = changes.iter().map(|change| change.uses).sum::<usize>();
    let mut items = vec![];
    for change in changes {
        let mut item = RenamedItem {
            id: change.id.clone(),
            draft: None,
            saved: None,
        };
        if let Some((before, after, _)) = change.file {
            let revision = revisions.get(&change.id).cloned().unwrap_or_default();
            undo.file(&change.id, before, revision.clone());
            item.saved = Some(SavedCopy {
                doc: after,
                revision,
            });
        }
        if let Some((before, after)) = change.draft {
            undo.draft(&change.id, before, after.clone());
            item.draft = Some(after);
        }
        items.push(item);
    }
    let local = move_values(&ctx, &scopes, &layers, &name, &to, &mut undo);
    if let Err(error) = local {
        // Files changed but local values did not: restore everything before reporting.
        undo.restore(&ctx, &HashMap::new()).await?;
        return Err(error);
    }
    ctx.emit(AppEvent::ValuesChanged { scopes: layers });
    let kept = undo.uses_local();
    let id = ctx.space()?.renames.keep(undo);
    Ok(Renamed {
        items,
        total: total + kept,
        undo: id,
    })
}

/// New version of each written item, by ID.
fn save(files: &mut Workspace, changes: &[Change]) -> Result<HashMap<String, String>, StoreError> {
    let saves: Vec<Save> = changes
        .iter()
        .filter_map(|change| {
            let (_, after, revision) = change.file.as_ref()?;
            Some(Save {
                id: change.id.clone(),
                doc: after.clone(),
                expected: Some(revision.clone()),
            })
        })
        .collect();
    let ids: Vec<String> = saves.iter().map(|save| save.id.clone()).collect();
    Ok(ids.into_iter().zip(files.save_all(saves)?).collect())
}

fn conflict(names: &[String], undo: &Undo) -> ApiError {
    let (from, to) = undo.names();
    ApiError::new(
        ErrorCode::Conflict,
        format!(
            "{} was edited after the rename, so it cannot be undone. To go back, rename {to} to {from}",
            names.join(", ")
        ),
    )
}
