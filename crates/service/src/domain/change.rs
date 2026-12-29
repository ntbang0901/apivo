//! Change history of an item, a collection or the whole workspace: from the versions the app keeps
//! locally, and from Git when the workspace is in a repository.

pub(crate) mod record;
mod restore;
mod sources;

use apivo_local::ChangeKind;
use apivo_store::{Kind, PartChange, diff};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::compare,
    route::{Nothing, Route},
};
use sources::{History, Point};

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
        Route::new("change.list", list),
        Route::new("change.show", show),
        Route::new("change.activity", activity),
    ];
    routes.extend(restore::routes());
    routes
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum HistoryAction {
    /// The version that existed before the first change the app saw.
    Baseline,
    Created,
    Edited,
    Moved,
    Removed,
    Restored,
    Imported,
    Synced,
    /// Changed by an AI agent.
    Agent,
}

impl From<ChangeKind> for HistoryAction {
    fn from(kind: ChangeKind) -> Self {
        match kind {
            ChangeKind::Baseline => Self::Baseline,
            ChangeKind::Created => Self::Created,
            ChangeKind::Edited => Self::Edited,
            ChangeKind::Moved => Self::Moved,
            ChangeKind::Removed => Self::Removed,
            ChangeKind::Restored => Self::Restored,
            ChangeKind::Imported => Self::Imported,
            ChangeKind::Synced => Self::Synced,
            ChangeKind::Agent => Self::Agent,
        }
    }
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VersionItem {
    item: String,
    name: String,
    kind: Option<Kind>,
    action: HistoryAction,
    /// Difference from the previous version.
    parts: Vec<PartChange>,
}

/// One save by the app, or one commit.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VersionView {
    /// To open or restore this version: `local:<number>` or `git:<commit hash>`.
    reference: String,
    /// Unix milliseconds.
    #[ts(type = "number")]
    at: i64,
    /// The committer. `null` for changes made on this machine.
    author: Option<String>,
    /// The commit message.
    title: Option<String>,
    items: Vec<VersionItem>,
}

/// Most versions shown at once.
const MOST: usize = 200;

#[derive(Deserialize, TS)]
struct ItemHistory {
    id: String,
}

/// History of one item; for a collection or folder, of everything inside. Newest first.
async fn list(ctx: Ctx, params: ItemHistory) -> Result<Vec<VersionView>, ApiError> {
    ctx.blocking(move |ctx| {
        let history = History::read(ctx)?;
        let mut found = history.local(Some(&params.id))?;
        found.extend(history.git(Some(&params.id))?);
        found.sort_by_key(|version| std::cmp::Reverse(version.at));
        Ok(found)
    })
    .await
}

/// Timeline of the whole workspace, newest first.
async fn activity(ctx: Ctx, _: Nothing) -> Result<Vec<VersionView>, ApiError> {
    ctx.blocking(|ctx| {
        let history = History::read(ctx)?;
        let mut found = history.local(None)?;
        found.extend(history.git(None)?);
        found.sort_by_key(|version| std::cmp::Reverse(version.at));
        found.truncate(MOST);
        Ok(found)
    })
    .await
}

#[derive(Deserialize, TS)]
struct ShowVersion {
    item: String,
    reference: String,
    /// Also shows secrets typed directly into the request.
    reveal: bool,
}

/// One version of an item, next to the previous one and the current one.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ShownVersion {
    /// As YAML. `null` when it did not exist then, or was deleted.
    before: Option<String>,
    after: Option<String>,
    current: Option<String>,
    /// Difference between this version and the current one.
    since: Vec<PartChange>,
    hidden: bool,
}

async fn show(ctx: Ctx, params: ShowVersion) -> Result<ShownVersion, ApiError> {
    ctx.blocking(move |ctx| {
        let history = History::read(ctx)?;
        let version = history.version(&params.item, &Point::parse(&params.reference)?)?;
        let current = history.current(&params.item);
        let since = match (version.kept(), &current) {
            (Some(kept), Some(current)) => diff(&kept.doc, current),
            _ => vec![],
        };
        let mut hidden = false;
        let mut text = |doc: Option<&apivo_store::Doc>| -> Result<Option<String>, ApiError> {
            let Some(doc) = doc else { return Ok(None) };
            let (text, covered) = compare::shown(doc, params.reveal)?;
            hidden |= covered;
            Ok(Some(text))
        };
        Ok(ShownVersion {
            before: text(version.before.as_ref().map(|parsed| &parsed.doc))?,
            after: text(version.after.as_ref().map(|parsed| &parsed.doc))?,
            current: text(current.as_ref())?,
            since,
            hidden,
        })
    })
    .await
}
