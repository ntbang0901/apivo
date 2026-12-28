//! What a run runs: the effective configuration and its requests.

use std::collections::HashSet;

use s1post_store::{MonitorDoc, RunConfig, RunCookies, Workspace};

use crate::{ApiError, ctx::Ctx};

/// By default a run may take this long.
const USUAL_LIMIT: u32 = 10 * 60 * 1000;

/// Shortest and longest run limit, in milliseconds.
pub const RUN_LIMITS: std::ops::RangeInclusive<u32> = 1000..=60 * 60 * 1000;

/// The configuration actually used.
pub(super) async fn config_of(
    ctx: &Ctx,
    doc: &MonitorDoc,
    timeout_ms: Option<u32>,
) -> Result<RunConfig, ApiError> {
    let mut config = doc.run.clone();
    // A monitor must not touch the user's cookies, and old cookies must not make it pass.
    config.cookies = RunCookies::Own;
    let limit = timeout_ms.unwrap_or(config.timeout_ms);
    config.timeout_ms = match limit {
        0 => USUAL_LIMIT,
        // A hand-edited file or one from Git may hold values outside this range.
        limit => limit.clamp(*RUN_LIMITS.start(), *RUN_LIMITS.end()),
    };
    if !doc.known.is_empty() {
        let targets = doc.targets.clone();
        let known: HashSet<String> = doc.known.iter().cloned().collect();
        let unknown = ctx
            .files(move |files| {
                let found = requests_of(files, &targets);
                Ok(found
                    .into_iter()
                    .filter(|request| !known.contains(&request.id))
                    .map(|request| request.id)
                    .collect::<Vec<_>>())
            })
            .await?;
        config.skip.extend(unknown);
    }
    Ok(config)
}

/// The scope the user chose requests in: folders and collections are themselves, single requests
/// mean their whole collections.
pub(super) fn scope_of(files: &Workspace, targets: &[String]) -> Vec<String> {
    let widened = targets.iter().map(|id| {
        let is_request = files
            .get(id)
            .is_ok_and(|entry| matches!(entry.doc.as_ref(), s1post_store::Doc::Request(_)));
        let top = is_request.then(|| files.lineage(id).last().map(|top| top.id.clone()));
        top.flatten().unwrap_or_else(|| id.clone())
    });
    widened.collect()
}

/// Every request inside what the monitor runs, in tree order.
pub(super) struct Found {
    pub id: String,
    pub name: String,
    pub method: String,
    /// Collection name, then folders.
    pub path: Vec<String>,
}

pub(super) fn requests_of(files: &Workspace, targets: &[String]) -> Vec<Found> {
    let mut found = vec![];
    let mut seen = HashSet::new();
    let mut waiting: Vec<&str> = targets.iter().rev().map(String::as_str).collect();
    while let Some(id) = waiting.pop() {
        let Ok(entry) = files.get(id) else { continue };
        if !seen.insert(id) {
            continue;
        }
        if let s1post_store::Doc::Request(request) = entry.doc.as_ref() {
            let mut path: Vec<String> = files
                .lineage(id)
                .into_iter()
                .skip(1)
                .map(|entry| entry.doc.name().to_owned())
                .collect();
            path.reverse();
            found.push(Found {
                id: id.to_owned(),
                name: request.name.clone(),
                method: request.method.clone(),
                path,
            });
        }
        waiting.extend(entry.children.iter().rev().map(String::as_str));
    }
    found
}
