//! Checks every enabled monitor at one time: which is due, which missed.

use std::collections::HashMap;

use s1post_local::{MonitorRow, PointFilter};
use s1post_monitor::Schedule;
use s1post_store::{MonitorEntry, Workspace, read_monitors};
use tokio::task::JoinHandle;

use super::{
    after::after,
    locks,
    points::{MonitorPoint, PointOutcome},
    purge::purge,
    run::close_dead,
    scheduled::run_due,
    turn::consider,
};
use crate::{ApiError, App, domain::trash::DAY, space::lock};

#[derive(Default)]
pub(super) struct Pass {
    pub(super) runs: Vec<JoinHandle<()>>,
    /// The earliest upcoming slot.
    pub(super) next: Option<i64>,
    pub(super) has_enabled: bool,
}

pub(super) async fn pass(app: &App, at: i64) -> Result<Pass, ApiError> {
    recover(app)?;
    let days = i64::from(app.settings().trash_days);
    if days > 0 {
        purge(app, at - days * DAY)?;
    }
    let mut rows = app.db().enabled_monitors()?;
    let extra = lock(&app.clock().extra).clone();
    for ((workspace, monitor), handled) in extra {
        let is_listed = rows
            .iter()
            .any(|row| row.workspace == workspace && row.monitor == monitor);
        if !is_listed {
            rows.push(MonitorRow {
                workspace,
                monitor,
                enabled: false,
                since: handled,
                handled,
                schedule: String::new(),
                failures: 0,
                health: "unknown".into(),
                removed_at: None,
                removed: None,
                removed_path: None,
            });
        }
    }
    if let Some(only) = &*lock(&app.clock().only) {
        rows.retain(|row| only.contains(&row.workspace));
    }
    let mut pass = Pass {
        has_enabled: !rows.is_empty(),
        ..Pass::default()
    };
    let mut folders: HashMap<String, Result<Vec<MonitorEntry>, String>> = HashMap::new();
    for row in rows {
        if !folders.contains_key(&row.workspace) {
            let found = files_of(app, &row.workspace).await;
            folders.insert(row.workspace.clone(), found);
        }
        let entry = match &folders[&row.workspace] {
            Ok(entries) => entries.iter().find(|entry| entry.id == row.monitor),
            Err(why) => {
                unreadable(app, &row, why, at)?;
                continue;
            }
        };
        // A removed file does not run, but what the machine recorded stays until the file returns.
        let Some(entry) = entry else {
            pass_by(app, &row, at)?;
            continue;
        };
        if let Some(due) = consider(app, &row, entry, at, &mut pass.next)? {
            pass.runs.push(tokio::spawn(run_due(app.clone(), due)));
        }
    }
    Ok(pass)
}

/// Reads only `monitors/`, not the whole workspace.
async fn files_of(app: &App, workspace: &str) -> Result<Vec<MonitorEntry>, String> {
    let row = app
        .db()
        .workspace(workspace)
        .map_err(|error| error.to_string())?;
    let path = row.ok_or("the app no longer knows this workspace")?.path;
    let read = tokio::task::spawn_blocking(move || {
        let root = std::path::Path::new(&path);
        if !Workspace::is_workspace(root) {
            return Err(format!(
                "cannot find a workspace at {path}. Check that the drive is mounted and the app \
                 may read that folder"
            ));
        }
        read_monitors(root).map_err(|error| error.to_string())
    });
    read.await.map_err(|error| error.to_string())?
}

/// Records one blocked run per streak of the same reason, not one per wake-up.
pub(super) fn record_once(
    app: &App,
    row: &MonitorRow,
    at: i64,
    note: String,
) -> Result<(), ApiError> {
    let newest = PointFilter {
        limit: Some(1),
        ..PointFilter::default()
    };
    let last = app.db().points(&row.workspace, &row.monitor, &newest)?;
    if last.first().is_some_and(|last| last.point.note == note) {
        return Ok(());
    }
    let point = MonitorPoint {
        at,
        outcome: PointOutcome::Blocked,
        note,
        ..MonitorPoint::default()
    };
    after(app, &row.workspace, &row.monitor, point).map(drop)
}

/// Skips slots that came while it was unknown what to run, on the remembered schedule. Otherwise,
/// once the file works they would count as missed because the machine was off. `true` when a slot
/// was just skipped.
pub(super) fn pass_by(app: &App, row: &MonitorRow, at: i64) -> Result<bool, ApiError> {
    if !row.enabled {
        let key = (row.workspace.clone(), row.monitor.clone());
        lock(&app.clock().extra).insert(key, at);
        return Ok(false);
    }
    let due = row
        .schedule
        .split_once('|')
        .and_then(|(cron, zone)| Schedule::parse(cron, zone).ok())
        .and_then(|cron| cron.slots(row.handled.max(row.since), at));
    let Some(slots) = due else { return Ok(false) };
    let db = app.db();
    Ok(db.claim_slot(&row.workspace, &row.monitor, slots.last)?)
}

/// Each slot with an unreadable file is reported, but the same reason in a row only once.
fn unreadable(app: &App, row: &MonitorRow, why: &str, at: i64) -> Result<(), ApiError> {
    match pass_by(app, row, at)? {
        true => record_once(app, row, at, why.to_owned()),
        false => Ok(()),
    }
}

/// A run still marked running whose monitor lock nobody holds belongs to a dead process.
fn recover(app: &App) -> Result<(), ApiError> {
    for (workspace, monitor) in app.db().running_monitors()? {
        if let Some(_held) = locks::of_monitor(app, &workspace, &monitor)? {
            close_dead(app, &workspace, &monitor)?;
        }
    }
    Ok(())
}
