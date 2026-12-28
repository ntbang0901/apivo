//! Moves everything in the scratch space into an existing workspace, and can move it back.

mod data;
mod monitors;

use std::collections::{BTreeMap, BTreeSet};

use s1post_local::Handover;
use s1post_store::{Doc, GLOBALS, StoreError, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use self::data::DataCopy;
use super::scratch;
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::{
        cookies::{self, CookieSlot},
        grpc::carry,
        item::{move_whole, take_back},
        mock, monitor, presets,
    },
    values::Layer,
};

#[derive(Deserialize, TS)]
pub(super) struct Absorb {
    /// Directory of the receiving workspace.
    to: String,
    collections: bool,
    environments: bool,
    datasets: bool,
    history: bool,
    drafts: bool,
}

/// One item move, enough to revert.
#[derive(Clone, Serialize, Deserialize, TS)]
struct MovedItems {
    created: Vec<String>,
    trash: Vec<String>,
}

/// What was moved. The UI keeps it to undo.
#[derive(Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct Receipt {
    /// Directories of the scratch space and the receiving workspace.
    from: String,
    to: String,
    items: Vec<MovedItems>,
    monitors: Vec<String>,
    /// Dataset data files copied over.
    data: Vec<DataCopy>,
    /// gRPC definitions and shared mock code copied over.
    files: Vec<String>,
    history: Vec<i64>,
    runs: Vec<i64>,
    drafts: Vec<String>,
    tokens: Vec<String>,
    /// Drafts that lost their target collection because it stayed: draft ID and collection ID.
    orphaned: Vec<(String, String)>,
    environments: Vec<String>,
    /// Secret value owner names before and after the move.
    owners: Vec<(String, String)>,
    /// Mock IDs before and after the move.
    mocks: Vec<(String, String)>,
    /// Globals added to the receiving workspace.
    globals: Vec<String>,
    /// Header presets added to the receiving workspace.
    presets: Vec<String>,
    cookies: Vec<CookieSlot>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct Absorbed {
    receipt: Receipt,
    /// Globals with the same name and another value: the receiving workspace keeps its own.
    kept_globals: Vec<String>,
    /// Such files with other content in the same place: the receiving workspace keeps its copy.
    kept_files: BTreeSet<String>,
}

/// What clashed and therefore follows the receiving workspace.
#[derive(Default)]
struct Kept {
    globals: Vec<String>,
    files: BTreeSet<String>,
}

pub(super) fn refuse_running(ctx: &Ctx, workspace: &str) -> Result<(), ApiError> {
    if ctx.app.runs().is_busy(workspace) || monitor::is_running(&ctx.app, workspace)? {
        return Err(ApiError::refused(
            "the scratch space has an unfinished run. Stop it and try again",
        ));
    }
    Ok(())
}

pub(super) async fn everything(ctx: &Ctx, to: &str) -> Result<Absorbed, ApiError> {
    let params = Absorb {
        to: to.to_owned(),
        collections: true,
        environments: true,
        datasets: true,
        history: true,
        drafts: true,
    };
    move_out(ctx, params).await
}

pub(super) async fn absorb(ctx: Ctx, params: Absorb) -> Result<Absorbed, ApiError> {
    let _alone = ctx.app.scratch().lock().await;
    move_out(&ctx, params).await
}

/// The caller already holds the scratch space for itself.
async fn move_out(ctx: &Ctx, params: Absorb) -> Result<Absorbed, ApiError> {
    let row =
        scratch::current(ctx)?.ok_or_else(|| ApiError::not_found("the scratch space is empty"))?;
    let source = ctx.at(Some(row.path.clone())).await?;
    let target = ctx.at(Some(params.to.clone())).await?;
    if source.space()?.id == target.space()?.id {
        return Err(ApiError::invalid(
            "choose a workspace other than the scratch space",
        ));
    }
    refuse_running(ctx, &row.id)?;
    let mut receipt = Receipt {
        from: row.path,
        to: target.space()?.root.display().to_string(),
        ..Receipt::default()
    };
    match carry_over(&source, &target, &params, &mut receipt).await {
        Ok(kept) => {
            announce(&source, &target);
            Ok(Absorbed {
                receipt,
                kept_globals: kept.globals,
                kept_files: kept.files,
            })
        }
        Err(error) => {
            put_back(&source, &target, &receipt).await?;
            Err(error)
        }
    }
}

/// Returns everything to the scratch space as before the move.
pub(super) async fn unabsorb(ctx: Ctx, params: Unabsorb) -> Result<(), ApiError> {
    let _alone = ctx.app.scratch().lock().await;
    let receipt = params.receipt;
    let source = ctx.at(Some(receipt.from.clone())).await?;
    let target = ctx.at(Some(receipt.to.clone())).await?;
    let turned = |pairs: &[(String, String)]| {
        let pairs = pairs.iter();
        pairs.map(|(old, new)| (new.clone(), old.clone())).collect()
    };
    let moved: Vec<String> = receipt.mocks.iter().map(|(_, new)| new.clone()).collect();
    mock::stop_here(&target, &moved).await?;
    let back = Handover {
        history: receipt.history.clone(),
        runs: receipt.runs.clone(),
        monitors: receipt.monitors.clone(),
        drafts: receipt
            .drafts
            .iter()
            .map(|id| {
                let parent = receipt.orphaned.iter().find(|(draft, _)| draft == id);
                (id.clone(), parent.map(|(_, parent)| parent.clone().into()))
            })
            .collect(),
        tokens: receipt.tokens.clone(),
        environments: receipt.environments.clone(),
        owners: turned(&receipt.owners),
        mocks: turned(&receipt.mocks),
    };
    // Files first since they are more fragile, for example when the trash was emptied: history and
    // drafts then stay with their requests.
    put_back(&source, &target, &receipt).await?;
    ctx.db()
        .hand_over(&target.space()?.id, &source.space()?.id, &back)?;
    announce(&source, &target);
    Ok(())
}

#[derive(Deserialize, TS)]
pub(super) struct Unabsorb {
    receipt: Receipt,
}

/// Removes what was added to the receiving workspace, except database parts, which change in one
/// transaction.
async fn put_back(source: &Ctx, target: &Ctx, receipt: &Receipt) -> Result<(), ApiError> {
    let space = target.space()?;
    if !receipt.cookies.is_empty() {
        cookies::drop_slots(space.cookies(&target.app)?, &receipt.cookies);
        space.save_cookies(&target.app)?;
    }
    drop_globals(target, &receipt.globals).await?;
    monitors::put_back(source, target, &receipt.monitors).await?;
    presets::drop_added(target, &receipt.presets).await?;
    for moved in receipt.items.iter().rev() {
        take_back(source, target, &moved.created, &moved.trash).await?;
    }
    let from = source.space()?.root.clone();
    carry::take_back(from, space.root.clone(), receipt.files.clone()).await?;
    data::drop_copies(target, &receipt.data).await
}

fn announce(source: &Ctx, target: &Ctx) {
    source.emit(AppEvent::HistoryChanged);
    target.emit(AppEvent::HistoryChanged);
    target.emit(AppEvent::RunsChanged);
    source.emit(AppEvent::MonitorsChanged);
    target.emit(AppEvent::MonitorsChanged);
    target.emit(AppEvent::ValuesChanged {
        scopes: vec![GLOBALS.to_owned()],
    });
}

/// Items about to move, read before they leave the scratch space.
struct Leaving {
    collections: Vec<String>,
    mocks: Vec<String>,
    environments: Vec<String>,
    datasets: Vec<String>,
    /// Includes everything inside.
    all: BTreeSet<String>,
}

fn leaving(files: &Workspace, params: &Absorb) -> Leaving {
    let pick = |wanted: bool, ids: &[String]| if wanted { ids.to_vec() } else { vec![] };
    let mut found = Leaving {
        collections: pick(params.collections, files.collections()),
        mocks: pick(params.collections, files.mocks()),
        environments: pick(params.environments, files.environments()),
        datasets: pick(params.datasets, files.datasets()),
        all: BTreeSet::new(),
    };
    let mut waiting: Vec<String> = [
        &found.collections,
        &found.mocks,
        &found.environments,
        &found.datasets,
    ]
    .into_iter()
    .flatten()
    .cloned()
    .collect();
    while let Some(id) = waiting.pop() {
        if let Ok(entry) = files.get(&id) {
            waiting.extend(entry.children.iter().cloned());
        }
        found.all.insert(id);
    }
    found
}

/// Records each step in `receipt`, so failure at any step can be reverted.
async fn carry_over(
    source: &Ctx,
    target: &Ctx,
    params: &Absorb,
    receipt: &mut Receipt,
) -> Result<Kept, ApiError> {
    let mut kept = Kept::default();
    let wanted = Absorb {
        to: String::new(),
        ..*params
    };
    let leaving = source
        .files(move |files| Ok(leaving(files, &wanted)))
        .await?;
    // Environments go first, since collections keep only environments the destination has.
    for ids in [&leaving.environments, &leaving.collections] {
        carry_items(source, target, ids, receipt, &mut kept.files).await?;
    }
    // Stop first so `pm.state` is fully written before changing owner.
    mock::stop_here(source, &leaving.mocks).await?;
    let mocks = carry_items(source, target, &leaving.mocks, receipt, &mut kept.files).await?;
    receipt.mocks = leaving.mocks.iter().cloned().zip(mocks).collect();
    let paths = data::copy_files(source, target, &leaving.datasets, &mut receipt.data).await?;
    let datasets = &leaving.datasets;
    let datasets = carry_items(source, target, datasets, receipt, &mut kept.files).await?;
    data::point_to(target, datasets, paths).await?;
    if params.collections {
        monitors::carry(source, target, receipt).await?;
    }
    kept.globals = add_globals(source, target, &mut receipt.globals).await?;
    receipt.presets = presets::carry(source, target).await?;
    let space = target.space()?;
    let drafts = source.space()?;
    receipt.cookies =
        cookies::add_missing(drafts.cookies(&source.app)?, space.cookies(&target.app)?);
    if !receipt.cookies.is_empty() {
        space.save_cookies(&target.app)?;
    }
    let (from, to) = (&source.space()?.id, &space.id);
    let db = source.db();
    let mut handover = Handover {
        owners: receipt.owners.clone(),
        monitors: receipt.monitors.clone(),
        environments: leaving.environments.clone(),
        mocks: receipt.mocks.clone(),
        ..Handover::default()
    };
    if params.history {
        handover.history = db.history_ids(from)?;
        handover.runs = db.run_ids(from)?;
    }
    if params.collections {
        let mut tokens = db.tokens(from)?;
        tokens.sort_by_key(|token| !token.active);
        handover.tokens = tokens.into_iter().map(|token| token.id).collect();
    }
    if params.drafts {
        let taken = db.drafts(to)?;
        let mut definitions = vec![];
        for (id, draft) in db.drafts(from)? {
            let is_unsaved = draft["saved"].is_null();
            if taken.contains_key(&id) || !(is_unsaved || leaving.all.contains(&id)) {
                continue;
            }
            let doc = Doc::deserialize(&draft["doc"]).ok();
            definitions.extend(doc.as_ref().and_then(carry::definition_of).cloned());
            let lost = draft["parent"]
                .as_str()
                .filter(|parent| !leaving.all.contains(*parent));
            if let Some(parent) = lost {
                receipt.orphaned.push((id.clone(), parent.to_owned()));
            }
            handover.drafts.push((id, lost.map(|_| Value::Null)));
        }
        // Unsaved drafts are not among the moved items, so their files are copied separately.
        let roots = (source.space()?.root.clone(), space.root.clone());
        let carried = carry::carry(roots.0, roots.1, definitions, vec![]).await?;
        receipt.files.extend(carried.files);
        kept.files.extend(carried.kept);
    }
    db.hand_over(from, to, &handover)?;
    receipt.history = handover.history;
    receipt.runs = handover.runs;
    receipt.tokens = handover.tokens;
    receipt.drafts = handover.drafts.into_iter().map(|(id, _)| id).collect();
    receipt.environments = handover.environments;
    Ok(kept)
}

/// Returns the ID at the destination.
async fn carry_items(
    source: &Ctx,
    target: &Ctx,
    ids: &[String],
    receipt: &mut Receipt,
    kept_files: &mut BTreeSet<String>,
) -> Result<Vec<String>, ApiError> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let moved = move_whole(source, ids.to_vec(), &receipt.from, &receipt.to).await?;
    receipt.items.push(MovedItems {
        created: moved.created,
        trash: moved.trash,
    });
    receipt.files.extend(moved.files);
    kept_files.extend(moved.kept);
    for (old, new) in ids.iter().zip(&moved.ids) {
        receipt
            .owners
            .push((source.secret_owner(old)?, target.secret_owner(new)?));
    }
    Ok(moved.ids)
}

/// Global variable declaration rows in files.
fn declared(files: &Workspace) -> Vec<VariableDoc> {
    Layer::globals(files).variables
}

fn declare(files: &mut Workspace, variables: Vec<VariableDoc>) -> Result<(), StoreError> {
    let mut doc = files.get(GLOBALS)?.doc.as_ref().clone();
    if let Doc::Environment(doc) = &mut doc {
        doc.variables = variables;
    }
    files.save(GLOBALS, doc, None)?;
    Ok(())
}

/// Names of every global of a workspace, including those with only local values.
fn global_names(ctx: &Ctx, declared: &[VariableDoc]) -> Result<BTreeSet<String>, ApiError> {
    let local = ctx.db().local_values(&ctx.space()?.id, GLOBALS)?;
    let secrets = ctx.db().secrets(&ctx.secret_owner(GLOBALS)?)?;
    let local = local.into_iter().filter(|(_, value)| value.is_some());
    Ok(declared
        .iter()
        .map(|variable| variable.name.clone())
        .chain(local.map(|(name, _)| name))
        .chain(secrets.into_iter().map(|row| row.name))
        .collect())
}

/// The value in use of each global.
fn global_values(ctx: &Ctx, files: Vec<VariableDoc>) -> Result<BTreeMap<String, Value>, ApiError> {
    let layer = Layer {
        id: GLOBALS.to_owned(),
        name: String::new(),
        variables: files,
    };
    let merged = ctx.merge(&layer)?.scope.values.into_iter();
    let on = merged.filter(|variable| !variable.disabled);
    Ok(on.map(|variable| (variable.key, variable.value)).collect())
}

/// Adds globals the receiving workspace lacks. Returns names that clash with another value; it
/// keeps its own.
async fn add_globals(
    source: &Ctx,
    target: &Ctx,
    added: &mut Vec<String>,
) -> Result<Vec<String>, ApiError> {
    let theirs = source.files(|files| Ok(declared(files))).await?;
    let ours = target.files(|files| Ok(declared(files))).await?;
    let known = global_names(target, &ours)?;
    let coming = global_names(source, &theirs)?;
    let new: BTreeSet<&String> = coming.difference(&known).collect();
    let old_values = global_values(target, ours)?;
    let new_values = global_values(source, theirs.clone())?;
    let kept = coming
        .iter()
        .filter(|name| known.contains(*name) && old_values.get(*name) != new_values.get(*name))
        .cloned()
        .collect();
    added.extend(new.iter().map(|name| (*name).clone()));
    let lines: Vec<VariableDoc> = theirs
        .into_iter()
        .filter(|variable| new.contains(&variable.name))
        .collect();
    if !lines.is_empty() {
        target
            .files(move |files| {
                let mut variables = declared(files);
                variables.extend(lines);
                declare(files, variables)
            })
            .await?;
    }
    let local = source.db().local_values(&source.space()?.id, GLOBALS)?;
    let owner = source.secret_owner(GLOBALS)?;
    for name in new {
        if let Some(Some(value)) = local.get(name) {
            target.set_value(GLOBALS, name, value, false)?;
        }
        if source.db().has_secret(&owner, name)? {
            let value = source.secret(GLOBALS, name)?.unwrap_or_default();
            target.set_value(GLOBALS, name, &value.into(), true)?;
        }
    }
    Ok(kept)
}

async fn drop_globals(target: &Ctx, names: &[String]) -> Result<(), ApiError> {
    if names.is_empty() {
        return Ok(());
    }
    let dropped = names.to_vec();
    target
        .files(move |files| {
            let mut variables = declared(files);
            variables.retain(|variable| !dropped.contains(&variable.name));
            declare(files, variables)
        })
        .await?;
    let owner = target.secret_owner(GLOBALS)?;
    for name in names {
        target
            .db()
            .forget_local_value(&target.space()?.id, GLOBALS, name)?;
        target.db().remove_secret(&owner, name)?;
    }
    Ok(())
}
