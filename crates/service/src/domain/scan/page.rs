//! Scan results on this machine, grouped by value.

use std::path::Path;

use s1post_scan::{Confidence, manage_page};
pub(super) use s1post_shared::scan::ScanStatus;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::run::machine;
use crate::{ApiError, ctx::Ctx, domain::workspace::scratch, route::Nothing};

fn confidence_of(text: &str) -> Confidence {
    match text {
        "certain" => Confidence::Certain,
        "high" => Confidence::High,
        "medium" => Confidence::Medium,
        _ => Confidence::Low,
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanValue {
    key: String,
    status: ScanStatus,
    reason: String,
    rule: String,
    label: String,
    confidence: Confidence,
    masked: String,
    /// Once committed, so the key must still be revoked.
    committed: bool,
    /// The provider's key management page.
    manage: Option<String>,
    #[ts(type = "number")]
    first_seen: i64,
    #[ts(type = "number")]
    last_seen: i64,
    places: u32,
    /// IDs of workspaces holding this value.
    workspaces: Vec<String>,
    /// One of those places. Fully masked values are only told apart by place.
    example: Option<ScanExample>,
}

#[derive(Serialize, TS)]
pub(super) struct ScanExample {
    name: String,
    pointer: String,
    field: String,
}

#[derive(Serialize, TS)]
pub(super) struct ScanWorkspace {
    id: String,
    root: String,
    name: String,
    /// Scratch space: the UI names it by language.
    scratch: bool,
    /// Last scan of the whole workspace.
    #[ts(type = "number | null")]
    at: Option<i64>,
    items: u32,
    places: u32,
}

#[derive(Serialize, TS)]
pub(super) struct ScanReport {
    values: Vec<ScanValue>,
    workspaces: Vec<ScanWorkspace>,
}

pub(super) async fn list(ctx: Ctx, _: Nothing) -> Result<ScanReport, ApiError> {
    ctx.blocking(|ctx| {
        let runs = ctx.db().scan_runs()?;
        let workspaces = machine(ctx)?
            .into_iter()
            .map(|row| {
                let run = runs.iter().find(|run| run.workspace == row.id);
                ScanWorkspace {
                    at: run.map(|run| run.at),
                    items: run.map_or(0, |run| run.items),
                    places: run.map_or(0, |run| run.places),
                    scratch: scratch::holds(ctx, Path::new(&row.path)),
                    id: row.id,
                    root: row.path,
                    name: row.name,
                }
            })
            .collect();
        let mut values = vec![];
        for row in ctx.db().scan_values()? {
            let places = ctx.db().scan_places(&row.key)?;
            let example = places.into_iter().find(|place| !place.pointer.is_empty());
            values.push(ScanValue {
                status: ScanStatus::of(&row),
                manage: manage_page(&row.rule).map(str::to_owned),
                confidence: confidence_of(&row.confidence),
                key: row.key,
                reason: row.reason,
                rule: row.rule,
                label: row.label,
                masked: row.masked,
                committed: row.committed,
                first_seen: row.first_seen,
                last_seen: row.last_seen,
                places: row.places,
                workspaces: row.workspaces,
                example: example.map(|place| ScanExample {
                    name: place.name,
                    pointer: place.pointer,
                    field: place.field,
                }),
            });
        }
        Ok(ScanReport { values, workspaces })
    })
    .await
}

#[derive(Deserialize, TS)]
pub(super) struct ValueKey {
    key: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScanPlace {
    workspace: String,
    /// The workspace directory, to open or work with it.
    root: String,
    workspace_name: String,
    item: String,
    name: String,
    pointer: String,
    from: u32,
    to: u32,
    field: String,
    ignored: bool,
}

pub(super) async fn places(ctx: Ctx, params: ValueKey) -> Result<Vec<ScanPlace>, ApiError> {
    ctx.blocking(move |ctx| {
        let rows = ctx.db().scan_places(&params.key)?;
        let known = ctx.db().workspaces()?;
        let places = rows.into_iter().filter_map(|row| {
            let workspace = known.iter().find(|one| one.id == row.workspace)?;
            Some(ScanPlace {
                root: workspace.path.clone(),
                workspace_name: workspace.name.clone(),
                workspace: row.workspace,
                item: row.item,
                name: row.name,
                pointer: row.pointer,
                from: row.start,
                to: row.stop,
                field: row.field,
                ignored: row.ignored,
            })
        });
        Ok(places.collect())
    })
    .await
}
