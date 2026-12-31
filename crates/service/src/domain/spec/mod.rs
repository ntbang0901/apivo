//! Keeping a collection in step with the API specification it came from.

mod source;
mod view;
mod write;

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
};

use apivo_local::now;
use apivo_spec::drift::{self, Choices, Comparison};
use apivo_store::{CollectionSpec, Doc, Save, Tree, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use self::source::{Source, locate};
pub(crate) use self::view::SpecChange;
use crate::{ApiError, ctx::Ctx, route::Route, space::lock};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("spec.link", link),
        Route::new("spec.unlink", unlink),
        Route::new("spec.state", state),
        Route::new("spec.compare", compare),
        Route::new("spec.preview", preview),
        Route::new("spec.apply", apply),
        Route::new("spec.undo", undo),
    ]
}

/// The user imported these on this machine, so reading them again needs no question. Sources are as
/// the plan read them, before the writer made the ones inside the workspace relative.
pub(crate) fn trust_imported(ctx: &Ctx, sources: Vec<String>) -> Result<(), ApiError> {
    let root = ctx.space()?.root.clone();
    for text in sources {
        if let Ok(found) = locate(&root, &text) {
            source::trust(ctx, &found)?;
        }
    }
    Ok(())
}

/// A comparison shown to someone, and what it was made from.
struct Kept {
    space: String,
    collection: String,
    /// As the collection will write it.
    source: String,
    current: Tree,
    fresh: Tree,
    matches: Vec<(String, String)>,
    revisions: HashMap<String, String>,
}

/// Comparisons still open and applies that can still be undone.
#[derive(Default)]
pub(crate) struct Specs {
    open: Mutex<VecDeque<(String, Arc<Kept>)>>,
    done: Mutex<VecDeque<(String, write::Done)>>,
}

/// Each holds two whole collections.
const OPEN: usize = 4;
const UNDOABLE: usize = 10;

impl Specs {
    fn keep(&self, kept: Kept) -> String {
        let id = apivo_store::new_id();
        let mut open = lock(&self.open);
        open.push_back((id.clone(), Arc::new(kept)));
        while open.len() > OPEN {
            open.pop_front();
        }
        id
    }

    fn kept(&self, id: &str, space: &str) -> Result<Arc<Kept>, ApiError> {
        let open = lock(&self.open);
        let found = open.iter().find(|one| one.0 == id && one.1.space == space);
        found
            .map(|one| one.1.clone())
            .ok_or_else(|| ApiError::not_found("this comparison is closed; compare again"))
    }

    fn remember(&self, done: write::Done) -> String {
        let id = apivo_store::new_id();
        let mut all = lock(&self.done);
        all.push_back((id.clone(), done));
        while all.len() > UNDOABLE {
            all.pop_front();
        }
        id
    }

    fn take_done(&self, id: &str, space: &str) -> Result<write::Done, ApiError> {
        let mut all = lock(&self.done);
        let at = all
            .iter()
            .position(|one| one.0 == id && one.1.space == space);
        let done = at.and_then(|at| all.remove(at));
        done.map(|one| one.1)
            .ok_or_else(|| ApiError::not_found("there is nothing left to undo for this update"))
    }
}

/// The requests of a collection as they can be compared: links follow their original, and a file
/// that cannot be read is left alone.
fn comparable(files: &Workspace, tree: &mut Tree) {
    tree.children.retain(|child| {
        let problem = files
            .get(&child.id)
            .is_ok_and(|entry| entry.problem.is_some());
        let linked = matches!(child.doc.as_ref(), Doc::Request(doc) if doc.link.is_some());
        !problem && !linked
    });
    tree.children
        .iter_mut()
        .for_each(|child| comparable(files, child));
}

fn read_collection(
    files: &Workspace,
    id: &str,
) -> Result<(Tree, HashMap<String, String>), ApiError> {
    let mut tree = files.tree(id)?;
    if !matches!(tree.doc.as_ref(), Doc::Collection(_)) {
        return Err(ApiError::refused("this is not a collection"));
    }
    comparable(files, &mut tree);
    let mut revisions = HashMap::new();
    tree.visit(&mut |one| {
        if let Ok(entry) = files.get(&one.id) {
            revisions.insert(one.id.clone(), entry.revision.clone());
        }
    });
    Ok((tree, revisions))
}

fn record_of(tree: &Tree) -> CollectionSpec {
    match tree.doc.as_ref() {
        Doc::Collection(doc) => CollectionSpec::of(&doc.extra).unwrap_or_default(),
        _ => CollectionSpec::default(),
    }
}

#[derive(Clone, Deserialize, TS)]
pub(crate) struct SpecMatch {
    /// The operation, as a comparison named it.
    pub at: String,
    /// The request ID.
    pub request: String,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(crate) struct SpecCompareParams {
    pub collection: String,
    /// A file or address the user chose. Defaults to the linked one.
    pub source: Option<String>,
    pub matches: Option<Vec<SpecMatch>>,
    /// The user agreed to download from a host they had not chosen themselves.
    pub allow: Option<bool>,
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SpecComparison {
    /// The host to ask about before anything is downloaded. Nothing else is filled in then.
    pub consent: Option<String>,
    pub id: String,
    pub changes: Vec<SpecChange>,
    /// Requests that are already as the specification says.
    pub unchanged: usize,
    pub servers_changed: bool,
    pub source: String,
    /// An account or token was in the address and is not saved.
    pub stripped: bool,
}

/// Compares, without writing anything. `chosen` says the source came from this machine's user, who
/// therefore allows reading it.
pub(crate) async fn compare_with(
    ctx: &Ctx,
    params: SpecCompareParams,
    chosen: bool,
) -> Result<SpecComparison, ApiError> {
    let collection = params.collection.clone();
    let root = ctx.space()?.root.clone();
    let (current, revisions) = ctx
        .files(move |files| Ok(read_collection(files, &collection)))
        .await??;
    let record = record_of(&current);
    let given = params.source.filter(|source| !source.trim().is_empty());
    let text = given.clone().unwrap_or_else(|| record.source.clone());
    if text.is_empty() {
        return Err(ApiError::invalid(
            "this collection is not linked to a specification; choose one",
        ));
    }
    let found = locate(&root, &text)?;
    let allowed = (chosen && given.is_some()) || params.allow == Some(true);
    if !allowed && !source::may_read(ctx, &found)? {
        return match &found {
            Source::Address(url) => Ok(SpecComparison {
                consent: Some(url.host_str().unwrap_or_default().to_owned()),
                source: record.source,
                ..SpecComparison::default()
            }),
            Source::File(..) => Err(ApiError::refused(
                "the specification is outside the workspace; choose the file again to let the app read it",
            )),
        };
    }
    let tree = source::fresh(ctx, &found, record.options.clone()).await?;
    if allowed {
        source::trust(ctx, &found)?;
    }
    let (source, stripped) = source::written(&root, &found);
    let matches: Vec<(String, String)> = params
        .matches
        .unwrap_or_default()
        .into_iter()
        .map(|one| (one.at, one.request))
        .collect();
    let choices = Choices {
        matches: matches.clone(),
        ..Choices::default()
    };
    let (current, fresh, comparison) = tokio::task::spawn_blocking(move || {
        let comparison = drift::compare(&current, &tree, &choices);
        (current, tree, comparison)
    })
    .await?;
    let kept = Kept {
        space: ctx.space()?.id.clone(),
        collection: params.collection,
        source: source.clone(),
        current,
        fresh,
        matches,
        revisions,
    };
    Ok(SpecComparison {
        consent: None,
        unchanged: comparison.unchanged,
        servers_changed: comparison.servers_changed,
        changes: view::changes(&comparison),
        id: ctx.app.specs().keep(kept),
        source,
        stripped,
    })
}

async fn compare(ctx: Ctx, params: SpecCompareParams) -> Result<SpecComparison, ApiError> {
    compare_with(&ctx, params, true).await
}

#[derive(Deserialize, TS)]
struct SpecPreviewParams {
    comparison: String,
    change: u32,
}

#[derive(Serialize, TS)]
pub(crate) struct SpecPreview {
    /// The request as it is, empty for a new one.
    pub before: String,
    /// The request with this change taken, empty when there is nothing to take.
    pub after: String,
}

/// Recomputes a comparison, which is how its numbers keep their meaning.
fn again(kept: &Kept, choices: Choices) -> Comparison {
    let choices = Choices {
        matches: kept.matches.clone(),
        ..choices
    };
    drift::compare(&kept.current, &kept.fresh, &choices)
}

pub(crate) fn preview_of(
    ctx: &Ctx,
    comparison: &str,
    change: u32,
) -> Result<SpecPreview, ApiError> {
    let kept = ctx.app.specs().kept(comparison, &ctx.space()?.id)?;
    let found = again(&kept, Choices::default());
    let change = found.changes.into_iter().find(|one| one.n == change);
    let change = change.ok_or_else(|| ApiError::not_found("there is no such change"))?;
    view::preview(change)
}

async fn preview(ctx: Ctx, params: SpecPreviewParams) -> Result<SpecPreview, ApiError> {
    preview_of(&ctx, &params.comparison, params.change)
}

#[derive(Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub(crate) struct SpecApplyParams {
    pub comparison: String,
    /// Changes to take; for a decision, the specification's version.
    pub changes: Vec<u32>,
    /// Decisions settled by keeping what the collection has.
    pub keep: Option<Vec<u32>>,
    /// New operations not to be offered again.
    pub leave_out: Option<Vec<u32>>,
}

#[derive(Serialize, TS)]
pub(crate) struct SpecApplied {
    /// What `spec.undo` takes.
    pub undo: String,
    pub updated: usize,
    pub added: usize,
    /// Requests edited since the comparison, which were not touched.
    pub stale: Vec<String>,
}

async fn apply(ctx: Ctx, params: SpecApplyParams) -> Result<SpecApplied, ApiError> {
    let kept = ctx.app.specs().kept(&params.comparison, &ctx.space()?.id)?;
    let choices = Choices {
        take: params.changes.into_iter().collect(),
        keep: params.keep.unwrap_or_default().into_iter().collect(),
        leave_out: params.leave_out.unwrap_or_default().into_iter().collect(),
        matches: vec![],
    };
    let comparison = again(&kept, choices);
    let order = write::Order {
        collection: kept.collection.clone(),
        comparison,
        revisions: kept.revisions.clone(),
        source: kept.source.clone(),
        applied: now(),
    };
    let written = write::apply(&ctx, order).await?;
    Ok(SpecApplied {
        undo: ctx.app.specs().remember(written.done),
        updated: written.updated,
        added: written.added,
        stale: written.stale,
    })
}

#[derive(Deserialize, TS)]
struct SpecUndoParams {
    id: String,
}

async fn undo(ctx: Ctx, params: SpecUndoParams) -> Result<(), ApiError> {
    let done = ctx.app.specs().take_done(&params.id, &ctx.space()?.id)?;
    write::undo(&ctx, done).await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SpecLinkParams {
    collection: String,
    source: String,
    /// Import options, when they differ from how the collection was made.
    #[ts(type = "Record<string, JsonValue>")]
    options: Option<Map<String, Value>>,
}

#[derive(Serialize, TS)]
struct SpecLinked {
    source: String,
    /// An account or token was in the address and is not saved.
    stripped: bool,
}

/// Connects a collection to a specification. Requests already as it says are marked, so that later
/// changes are told apart from what the user wrote.
async fn link(ctx: Ctx, params: SpecLinkParams) -> Result<SpecLinked, ApiError> {
    let root = ctx.space()?.root.clone();
    let found = locate(&root, &params.source)?;
    let collection = params.collection.clone();
    let (current, revisions) = ctx
        .files(move |files| Ok(read_collection(files, &collection)))
        .await??;
    let old = record_of(&current);
    let options = params.options.unwrap_or(old.options.clone());
    let fresh = source::fresh(&ctx, &found, options.clone()).await?;
    source::trust(&ctx, &found)?;
    let (source, stripped) = source::written(&root, &found);
    let (marked, servers, hash) = tokio::task::spawn_blocking(move || {
        let done = drift::compare(&current, &fresh, &Choices::default());
        (done.updates, done.record.servers, done.record.hash)
    })
    .await?;
    let record = CollectionSpec {
        source: source.clone(),
        options,
        hash,
        servers,
        applied: Some(now()),
        left_out: old.left_out,
    };
    let id = params.collection;
    ctx.files(move |files| {
        let saves: Vec<Save> = marked
            .into_iter()
            .filter(|(id, _)| {
                files
                    .get(id)
                    .is_ok_and(|entry| revisions.get(id) == Some(&entry.revision))
            })
            .map(|(id, doc)| Save {
                id,
                doc: Doc::Request(Box::new(doc)),
                expected: None,
            })
            .collect();
        files.save_all(saves)?;
        Ok(write::put_record(files, &id, Some(&record)))
    })
    .await??;
    Ok(SpecLinked { source, stripped })
}

#[derive(Deserialize, TS)]
struct SpecCollection {
    collection: String,
}

async fn unlink(ctx: Ctx, params: SpecCollection) -> Result<(), ApiError> {
    ctx.files(move |files| Ok(write::put_record(files, &params.collection, None)))
        .await?
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct SpecState {
    /// Empty when the collection is not linked.
    source: String,
    /// When something was last taken from the specification.
    #[ts(type = "number | null")]
    applied: Option<i64>,
    /// The file differs from the one last taken from. An address is only read when asked.
    changed: bool,
    /// Why the file cannot be read now.
    problem: Option<String>,
}

async fn state(ctx: Ctx, params: SpecCollection) -> Result<SpecState, ApiError> {
    let root = ctx.space()?.root.clone();
    let record = ctx
        .files(move |files| {
            let entry = files.get(&params.collection)?;
            Ok(match entry.doc.as_ref() {
                Doc::Collection(doc) => CollectionSpec::of(&doc.extra),
                _ => None,
            })
        })
        .await?
        .unwrap_or_default();
    let mut state = SpecState {
        source: record.source.clone(),
        applied: record.applied,
        ..SpecState::default()
    };
    if record.source.is_empty() {
        return Ok(state);
    }
    match locate(&root, &record.source) {
        Ok(found @ Source::File(..)) if source::may_read(&ctx, &found)? => {
            let Source::File(path, _) = found else {
                return Ok(state);
            };
            let now = tokio::task::spawn_blocking(move || source::fingerprint(&path)).await?;
            match now {
                Some(now) => state.changed = !record.hash.is_empty() && now != record.hash,
                None => state.problem = Some("the specification file cannot be read".into()),
            }
        }
        Ok(_) => {}
        Err(error) => state.problem = Some(error.message),
    }
    Ok(state)
}
