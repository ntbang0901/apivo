//! How collections changed since the user chose the requests.

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;

use super::{config, run::MonitorId, view::found};
use crate::{ApiError, ctx::Ctx};

#[derive(Serialize, TS)]
pub(super) struct ChangedRequest {
    id: String,
    /// Empty when the request was deleted and is no longer in the trash.
    name: String,
    method: String,
    /// Collection name, then folders.
    path: Vec<String>,
}

/// How a collection differs from when the user fixed the request list.
#[derive(Default, Serialize, TS)]
pub(super) struct MonitorChanges {
    /// New requests the monitor has not run.
    added: Vec<ChangedRequest>,
    /// Requests that are gone.
    removed: Vec<ChangedRequest>,
}

pub(super) async fn changes(ctx: Ctx, params: MonitorId) -> Result<MonitorChanges, ApiError> {
    let doc = found(&ctx, &params.id).await?.doc;
    if doc.known.is_empty() {
        return Ok(MonitorChanges::default());
    }
    let (added, gone) = ctx
        .files(move |files| {
            let added = config::requests_of(files, &config::scope_of(files, &doc.targets))
                .into_iter()
                .filter(|request| !doc.known.contains(&request.id))
                .map(|request| ChangedRequest {
                    id: request.id,
                    name: request.name,
                    method: request.method,
                    path: request.path,
                })
                .collect();
            let gone: Vec<String> = doc
                .known
                .iter()
                .filter(|id| files.get(id).is_err())
                .cloned()
                .collect();
            Ok((added, gone))
        })
        .await?;
    let trashed: HashMap<String, String> = ctx
        .db()
        .trash()?
        .into_iter()
        .filter_map(|entry| Some((entry.origin.get("item")?.as_str()?.to_owned(), entry.name)))
        .collect();
    let removed = gone
        .into_iter()
        .map(|id| ChangedRequest {
            name: trashed.get(&id).cloned().unwrap_or_default(),
            id,
            method: String::new(),
            path: vec![],
        })
        .collect();
    Ok(MonitorChanges { added, removed })
}
