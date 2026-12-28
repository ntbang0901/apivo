//! Creates, changes, deletes and toggles monitors.

use s1post_local::now;
use s1post_monitor::{Schedule as Cron, local_timezone};
use s1post_store::{Kind, MonitorDoc, Schedule, StoreError};
use serde::Deserialize;
use ts_rs::TS;

use super::{
    config,
    run::MonitorId,
    view::{MonitorSummary, found, summary_of},
};
use crate::{ApiError, AppEvent, ctx::Ctx};

const NOTHING_TO_RUN: &str =
    "choose at least one collection, folder or request for the monitor to run";

/// Upcoming runs computed for someone editing a schedule.
const AHEAD: usize = 5;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct SaveMonitor {
    /// Empty creates.
    id: Option<String>,
    doc: MonitorDoc,
    revision: Option<String>,
    /// Enable on this machine. A new monitor is enabled unless said otherwise.
    enable: Option<bool>,
    /// `true` runs only the current requests, `false` always follows the collection. Unsaid fixes
    /// the list only when the user ordered it.
    pin: Option<bool>,
}

fn parsed(cron: &str, timezone: &str) -> Result<Cron, ApiError> {
    Cron::parse(cron, timezone).map_err(|error| ApiError::invalid(error.to_string()))
}

fn check_schedule(schedule: &Schedule) -> Result<(), ApiError> {
    // An empty schedule must still carry the right time zone, so filling it later just works.
    let cron = match schedule.cron.trim() {
        "" => "* * * * *",
        cron => cron,
    };
    parsed(cron, &schedule.timezone).map(drop)
}

pub(super) fn signature(schedule: &Schedule) -> String {
    format!("{}|{}", schedule.cron.trim(), schedule.timezone.trim())
}

pub(super) async fn save(ctx: Ctx, params: SaveMonitor) -> Result<MonitorSummary, ApiError> {
    let SaveMonitor {
        id,
        mut doc,
        revision,
        enable,
        pin,
    } = params;
    doc.name = doc.name.trim().to_owned();
    if doc.name.is_empty() {
        return Err(ApiError::invalid("the monitor needs a name"));
    }
    if doc.targets.is_empty() {
        return Err(ApiError::invalid(NOTHING_TO_RUN));
    }
    doc.schedule.cron = doc.schedule.cron.trim().to_owned();
    // Write the time zone into the file, so another machine with the same workspace runs at that
    // time.
    if id.is_none() && doc.schedule.timezone.is_empty() {
        doc.schedule.timezone = local_timezone();
    }
    check_schedule(&doc.schedule)?;
    let targets = doc.targets.clone();
    let requests = ctx
        .files(move |files| {
            for target in &targets {
                match files.get(target)?.kind {
                    Kind::Collection | Kind::Folder | Kind::Request => {}
                    Kind::Environment
                    | Kind::Dataset
                    | Kind::Mock
                    | Kind::WebSocket
                    | Kind::Grpc => {
                        return Err(StoreError::Refused(NOTHING_TO_RUN.into()));
                    }
                }
            }
            Ok(config::requests_of(
                files,
                &config::scope_of(files, &targets),
            ))
        })
        .await?;
    match pin.unwrap_or(doc.known.is_empty() && !doc.run.order.is_empty()) {
        true => doc.known = requests.into_iter().map(|request| request.id).collect(),
        false if pin == Some(false) => doc.known = vec![],
        false => {}
    }
    let is_new = id.is_none();
    let schedule = signature(&doc.schedule);
    let id = ctx
        .files(move |files| files.save_monitor(id.as_deref(), &doc, revision.as_deref()))
        .await?;
    let space = ctx.space()?.id.clone();
    let on = match enable {
        Some(on) => on,
        None if is_new => true,
        None => ctx
            .db()
            .monitor_row(&space, &id)?
            .is_some_and(|row| row.enabled && row.removed_at.is_none()),
    };
    switch(&ctx, &id, on, &schedule).await?;
    summary_of(&ctx, &id).await
}

async fn switch(ctx: &Ctx, id: &str, on: bool, schedule: &str) -> Result<(), ApiError> {
    let space = ctx.space()?.clone();
    if on {
        let root = space.root.display().to_string();
        let row = ctx.db().workspace(&space.id)?;
        // The clock finds workspaces by this path. Overwriting needlessly reorders the recent list.
        if row.is_none_or(|row| row.path != root) {
            let (manifest, name) = ctx
                .files(|files| {
                    let manifest = files.manifest();
                    Ok((manifest.id.clone(), manifest.name.clone()))
                })
                .await?;
            ctx.db()
                .remember_workspace(&space.id, &manifest, &root, &name)?;
        }
    }
    ctx.db()
        .enable_monitor(&space.id, id, on, schedule, now())?;
    ctx.emit(AppEvent::MonitorsChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
pub(super) struct EnableMonitor {
    id: String,
    on: bool,
}

pub(super) async fn enable(ctx: Ctx, params: EnableMonitor) -> Result<MonitorSummary, ApiError> {
    let entry = found(&ctx, &params.id).await?;
    switch(&ctx, &entry.id, params.on, &signature(&entry.doc.schedule)).await?;
    summary_of(&ctx, &entry.id).await
}

/// The file is deleted; its content stays on this machine, recoverable within the trash retention.
pub(super) async fn remove(ctx: Ctx, params: MonitorId) -> Result<(), ApiError> {
    let id = found(&ctx, &params.id).await?.id;
    let (text, path) = {
        let id = id.clone();
        ctx.files(move |files| files.take_monitor(&id)).await?
    };
    ctx.db()
        .bin_monitor(&ctx.space()?.id, &id, &text, &path, now())?;
    ctx.emit(AppEvent::MonitorsChanged);
    Ok(())
}

pub(super) async fn restore(ctx: Ctx, params: MonitorId) -> Result<MonitorSummary, ApiError> {
    let id = params.id;
    let space = ctx.space()?.id.clone();
    let row = ctx.db().monitor_row(&space, &id)?;
    let removed = row.and_then(|row| Some((row.removed?, row.removed_path.unwrap_or_default())));
    if let Some((text, path)) = removed {
        let wanted = id.clone();
        ctx.files(move |files| match files.monitor(&wanted) {
            // Git already brought the file back.
            Ok(_) => Ok(()),
            Err(_) => files.put_monitor(&text, &path),
        })
        .await?;
        ctx.db().unbin_monitor(&space, &id, now())?;
        ctx.emit(AppEvent::MonitorsChanged);
    }
    summary_of(&ctx, &id).await
}

#[derive(Deserialize, TS)]
pub(super) struct NextRuns {
    cron: String,
    /// Empty means the machine's time zone.
    timezone: String,
}

/// Upcoming times of a schedule being edited.
pub(super) async fn next(_: Ctx, params: NextRuns) -> Result<Vec<i64>, ApiError> {
    Ok(parsed(&params.cron, &params.timezone)?.next(now(), AHEAD))
}
