//! Reads and changes items of the tree.

mod carry;
mod left;
mod survey;
mod transfer;

pub(crate) use transfer::{move_whole, take_back};

use std::collections::BTreeMap;

use apivo_store::{
    AuthDoc, CheckDoc, Doc, Entry, Field, Kind, Place, Placed, Scripts, SendSettings, StoreError,
    Tree,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub(crate) use apivo_shared::names::copy_name;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::{agent, cookies, rename::EditedDoc, trash, vault},
    route::Route,
};
use carry::Brought;
use transfer::{LeftVariables, carry_values};

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
        Route::new("item.read", read),
        Route::new("item.lineage", lineage),
        Route::new("item.save", save),
        Route::new("item.create", create),
        Route::new("item.rename", rename),
        Route::new("item.move", relocate),
        Route::new("item.putBack", put_back),
        Route::new("item.link", link),
        Route::new("item.relink", relink),
        Route::new("item.duplicate", duplicate),
        Route::new("item.remove", remove),
        Route::new("item.tree", tree),
        Route::new("item.insert", insert),
    ];
    routes.extend(survey::routes());
    routes.extend(transfer::routes());
    routes
}

#[derive(Deserialize, TS)]
struct ItemId {
    id: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ItemView {
    id: String,
    kind: Kind,
    doc: Doc,
    /// Sent back on save, to detect outside edits.
    revision: String,
    path: String,
    /// IDs of the containing levels, collection first.
    ancestors: Vec<String>,
}

async fn read(ctx: Ctx, params: ItemId) -> Result<ItemView, ApiError> {
    ctx.files(move |files| {
        let entry = files.get(&params.id)?;
        if let Some(problem) = &entry.problem {
            return Err(StoreError::Broken(problem.message.clone()));
        }
        let mut ancestors: Vec<String> = files
            .lineage(&params.id)
            .iter()
            .skip(1)
            .map(|entry| entry.id.clone())
            .collect();
        ancestors.reverse();
        Ok(ItemView {
            id: entry.id.clone(),
            kind: entry.kind,
            doc: entry.doc.as_ref().clone(),
            revision: entry.revision.clone(),
            path: entry.path.display().to_string(),
            ancestors,
        })
    })
    .await
}

/// A level containing a request, and what the request inherits from it.
#[derive(Serialize, TS)]
struct ParentLevel {
    id: String,
    kind: Kind,
    name: String,
    headers: Vec<Field>,
    auth: Option<AuthDoc>,
    scripts: Scripts,
    checks: Vec<CheckDoc>,
    settings: SendSettings,
}

/// From this folder or collection up to the outermost collection.
async fn lineage(ctx: Ctx, params: ItemId) -> Result<Vec<ParentLevel>, ApiError> {
    ctx.files(move |files| {
        files.get(&params.id)?;
        let line = files.lineage(&params.id);
        Ok(line.iter().filter_map(|entry| level(entry)).collect())
    })
    .await
}

fn level(entry: &Entry) -> Option<ParentLevel> {
    let (headers, auth, scripts, checks, settings) = match entry.doc.as_ref() {
        Doc::Collection(doc) => (
            &doc.headers,
            &doc.auth,
            &doc.scripts,
            &doc.checks,
            &doc.settings,
        ),
        Doc::Folder(doc) => (
            &doc.headers,
            &doc.auth,
            &doc.scripts,
            &doc.checks,
            &doc.settings,
        ),
        Doc::Request(_)
        | Doc::Environment(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => return None,
    };
    Some(ParentLevel {
        id: entry.id.clone(),
        kind: entry.kind,
        name: entry.doc.name().to_owned(),
        headers: headers.clone(),
        auth: auth.clone(),
        scripts: scripts.clone(),
        checks: checks.clone(),
        settings: settings.clone(),
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SaveItem {
    id: String,
    doc: Doc,
    /// The version being edited. Empty overwrites even if the file changed.
    revision: Option<String>,
}

#[derive(Serialize, TS)]
struct Saved {
    revision: String,
}

async fn save(ctx: Ctx, params: SaveItem) -> Result<Saved, ApiError> {
    let new = scripts_of(&params.doc).cloned();
    let (id, saved) = (params.id.clone(), params.doc.clone());
    let wanted = id.clone();
    let before = ctx
        .files(move |files| Ok(files.get(&wanted).ok().map(|entry| entry.doc.clone())))
        .await?;
    agent::note_saved_scripts(&ctx, &id, before.as_deref(), &saved)?;
    let (revision, root, old) = ctx
        .files(move |files| {
            if params.revision.is_none() {
                files.reload()?;
            }
            let line = files.lineage(&params.id);
            let root = line.last().map(|entry| entry.id.clone());
            let old = line
                .first()
                .and_then(|entry| scripts_of(&entry.doc).cloned());
            let revision = files.save(&params.id, params.doc, params.revision.as_deref())?;
            Ok((revision, root, old))
        })
        .await?;
    if let (Some(root), Some(new)) = (root, new) {
        vault::follow_edit(&ctx, &root, old.as_ref(), &new)?;
        cookies::follow_edit(&ctx, &root, old.as_ref(), &new)?;
    }
    Ok(Saved { revision })
}

fn scripts_of(doc: &Doc) -> Option<&Scripts> {
    match doc {
        Doc::Collection(doc) => Some(&doc.scripts),
        Doc::Folder(doc) => Some(&doc.scripts),
        Doc::Request(doc) => Some(&doc.scripts),
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => None,
        Doc::WebSocket(_) | Doc::Grpc(_) => None,
    }
}

/// Where to put the item. Without `index` at the end, without `parent` at the top level.
#[derive(Clone, Default, Deserialize, TS)]
#[serde(default)]
#[ts(optional_fields)]
pub(crate) struct Spot {
    pub parent: Option<String>,
    pub index: Option<usize>,
}

impl From<Spot> for Place {
    fn from(spot: Spot) -> Self {
        Self {
            parent: spot.parent,
            index: spot.index,
        }
    }
}

#[derive(Deserialize, TS)]
struct CreateItem {
    doc: Doc,
    place: Spot,
}

#[derive(Serialize, TS)]
pub(crate) struct Created {
    pub id: String,
}

async fn create(ctx: Ctx, params: CreateItem) -> Result<Created, ApiError> {
    ctx.files(move |files| {
        let id = files.add(params.doc, &params.place.into())?;
        Ok(Created { id })
    })
    .await
}

#[derive(Deserialize, TS)]
struct RenameItem {
    id: String,
    name: String,
}

async fn rename(ctx: Ctx, params: RenameItem) -> Result<Saved, ApiError> {
    ctx.files(move |files| {
        let mut doc = files.get(&params.id)?.doc.as_ref().clone();
        doc.set_name(params.name.trim());
        let revision = files.save(&params.id, doc, None)?;
        Ok(Saved { revision })
    })
    .await
}

#[derive(Deserialize, TS)]
struct MoveItems {
    ids: Vec<String>,
    place: Spot,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct Relocate {
    ids: Vec<String>,
    place: Spot,
    /// Copies along variables of the old collection the new place lacks.
    bring: Option<bool>,
}

#[derive(Serialize, TS)]
struct Moved {
    /// Old places of every moved item, to undo with `item.putBack`.
    undo: Vec<Placed>,
    brought: Option<Brought>,
}

async fn relocate(ctx: Ctx, params: Relocate) -> Result<Moved, ApiError> {
    let Relocate { ids, place, bring } = params;
    let into = place.parent.clone().filter(|_| bring == Some(true));
    let mut left = None;
    if let Some(into) = into {
        // Computed before moving, since afterwards where they came from is lost.
        let used = left::used_by(&ctx, ids.clone()).await?;
        left = Some(left::missing_in(&ctx, &into, used).await?);
    }
    let undo = ctx
        .files(move |files| files.relocate(&ids, &place.into()))
        .await?;
    let brought = match left {
        Some((scope, left)) if !left.is_empty() => {
            match carry::bring(&ctx, scope, left).await {
                Ok(brought) => Some(brought),
                // If variables cannot be copied, treat it as not moved, since requests would break
                // in the new place.
                Err(error) => {
                    ctx.files(move |files| files.put_back(&undo)).await?;
                    return Err(error);
                }
            }
        }
        _ => None,
    };
    Ok(Moved { undo, brought })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct PutBack {
    places: Vec<Placed>,
    brought: Option<Brought>,
}

async fn put_back(ctx: Ctx, params: PutBack) -> Result<(), ApiError> {
    let is_back = ctx
        .files(move |files| {
            files.put_back(&params.places)?;
            let mut places = params.places.iter();
            Ok(!places.any(|place| files.is_away_from(place)))
        })
        .await?;
    if !is_back {
        // Copied variables stay too, since requests still need them here.
        return Err(ApiError::refused(
            "the old location is gone, so the item stays where it is now",
        ));
    }
    match params.brought {
        Some(brought) => carry::take_out(&ctx, brought).await,
        None => Ok(()),
    }
}

#[derive(Serialize, TS)]
struct CreatedItems {
    ids: Vec<String>,
}

/// Adds linked copies of these items: each new request follows its original.
async fn link(ctx: Ctx, params: MoveItems) -> Result<CreatedItems, ApiError> {
    ctx.files(move |files| {
        let ids = params.ids.iter();
        let copies: Result<Vec<Tree>, StoreError> = ids
            .map(|id| files.tree(id).map(|tree| tree.as_links()))
            .collect();
        let ids = files.insert_all(&copies?, &params.place.into())?;
        Ok(CreatedItems { ids })
    })
    .await
}

#[derive(Deserialize, TS)]
struct Relink {
    id: String,
    /// The request that becomes the original.
    to: String,
}

async fn relink(ctx: Ctx, params: Relink) -> Result<(), ApiError> {
    ctx.files(move |files| files.relink(&params.id, &params.to))
        .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct DuplicateItem {
    id: String,
    name: Option<String>,
    /// Versions being edited: the copy takes the text the user sees rather than the file's.
    drafts: Option<Vec<EditedDoc>>,
}

#[derive(Serialize, TS)]
struct Duplicated {
    id: String,
    /// Secrets the copy has no value for.
    secrets: Vec<LeftVariables>,
}

async fn duplicate(ctx: Ctx, params: DuplicateItem) -> Result<Duplicated, ApiError> {
    let old = params.id.clone();
    let id = ctx
        .files(move |files| {
            let drafts = params.drafts.into_iter().flatten();
            let edited: BTreeMap<_, _> = drafts.map(|draft| (draft.id, draft.doc)).collect();
            let name = match params.name {
                Some(name) => name,
                None => copy_name(files, &params.id, edited.get(&params.id).map(Doc::name))?,
            };
            let copy = files.duplicate_edited(&params.id, &name, &edited)?;
            super::mock::detach_copy(files, &copy)?;
            Ok(copy)
        })
        .await?;
    let secrets = carry_values(&ctx, &ctx, &[(old, id.clone())]).await?;
    Ok(Duplicated { id, secrets })
}

#[derive(Deserialize, TS)]
struct RemoveItems {
    ids: Vec<String>,
}

#[derive(Serialize, TS)]
struct RemovedItems {
    /// IDs in the trash, to undo.
    trash: Vec<String>,
    /// Linked copies elsewhere that became standalone requests.
    detached: usize,
}

async fn remove(ctx: Ctx, params: RemoveItems) -> Result<RemovedItems, ApiError> {
    let folder = trash::folder(&ctx)?;
    let (thrown, failure) = ctx
        .files(move |files| Ok(trash::throw(files, &params.ids, &folder)))
        .await?;
    // On failure midway what was deleted must still be in the trash.
    let trash = trash::remember(&ctx, &thrown)?;
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(RemovedItems {
            trash,
            detached: thrown.iter().map(|one| one.removed.detached).sum(),
        }),
    }
}

/// An item with everything inside.
#[derive(Clone, Serialize, Deserialize, TS)]
pub(crate) struct ItemTree {
    pub id: String,
    pub doc: Doc,
    #[serde(default)]
    pub children: Vec<ItemTree>,
}

impl From<&Tree> for ItemTree {
    fn from(tree: &Tree) -> Self {
        Self {
            id: tree.id.clone(),
            doc: tree.doc.as_ref().clone(),
            children: tree.children.iter().map(Self::from).collect(),
        }
    }
}

impl From<ItemTree> for Tree {
    fn from(tree: ItemTree) -> Self {
        Self {
            id: tree.id,
            doc: tree.doc.into(),
            children: tree.children.into_iter().map(Self::from).collect(),
        }
    }
}

async fn tree(ctx: Ctx, params: ItemId) -> Result<ItemTree, ApiError> {
    ctx.files(move |files| Ok(ItemTree::from(&files.tree(&params.id)?)))
        .await
}

#[derive(Deserialize, TS)]
struct InsertTree {
    tree: ItemTree,
    place: Spot,
}

/// Adds a whole tree, for paste or import.
async fn insert(ctx: Ctx, params: InsertTree) -> Result<Created, ApiError> {
    ctx.files(move |files| {
        let id = files.insert(&params.tree.into(), &params.place.into())?;
        Ok(Created { id })
    })
    .await
}
