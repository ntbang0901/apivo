//! One scheduled run, from being due to finishing.

use std::time::Duration;

use apivo_local::now;
use apivo_monitor::keep_awake;
use apivo_store::Workspace;

use super::{
    after::after,
    conditions, locks,
    points::{MonitorPoint, PointOutcome},
    run::{Begun, Order, begin_held},
    turn::Due,
};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::run::result::RunTrigger,
    space::{Space, lock},
};

/// While waiting for the network, ask again after this.
const RETRY: Duration = Duration::from_secs(2);

/// The workspace to run in: shared if open, otherwise opened for this run only.
async fn workspace_of(app: &App, id: &str) -> Result<Ctx, ApiError> {
    let space = match app.space(id) {
        // Opened with `attach` nothing listens for changes, and `monitor watch` keeps it open very
        // long.
        Some(space) if !space.is_watched() => {
            let (app, stale) = (app.clone(), space.clone());
            tokio::task::spawn_blocking(move || stale.edit(&app, |files| files.reload().map(drop)))
                .await??;
            space
        }
        Some(space) => space,
        None => {
            let row = app.db().workspace(id)?;
            let path = row
                .ok_or_else(|| ApiError::not_found("the app no longer knows this workspace"))?
                .path;
            let files = tokio::task::spawn_blocking(move || Workspace::open(path)).await??;
            Space::quiet(app, id.to_owned(), files)?
        }
    };
    Ok(Ctx {
        app: app.clone(),
        space: Some(space),
        monitor: None,
        agent: None,
    })
}

/// The slot is claimed, so even a run that cannot happen must be recorded.
fn blocked(app: &App, workspace: &str, monitor: &str, slot: i64, error: ApiError) {
    let point = MonitorPoint {
        at: now(),
        slot: Some(slot),
        outcome: PointOutcome::Blocked,
        note: error.message,
        ..MonitorPoint::default()
    };
    if let Err(error) = after(app, workspace, monitor, point) {
        app.diary()
            .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
    }
}

pub(super) async fn run_due(app: App, due: Due) {
    let key = due.key();
    run(&app, due).await;
    lock(&app.clock().pending).remove(&key);
}

async fn run(app: &App, mut due: Due) {
    let at_once = app.clock().at_once.clone();
    let _turn = at_once.acquire_owned().await;
    // Without a route wait a while, then run anyway, since the target may be this machine.
    let waiting = tokio::time::Instant::now();
    let wait = conditions::network_wait(app);
    while !conditions::has_route(app) && waiting.elapsed() < wait {
        tokio::time::sleep(RETRY.min(wait / 10)).await;
    }
    // Claim the slot after waiting: a process killed while waiting leaves it for the next one.
    match due.claim(app) {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            app.diary()
                .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
            return;
        }
    }
    let Due {
        workspace,
        monitor,
        slot,
        held,
        ..
    } = due;
    let _awake = keep_awake();
    let mut held = Some(held);
    // If the machine slept midway, run exactly once more.
    for _ in 0..2 {
        let held = match held.take() {
            Some(held) => held,
            None => match locks::of_monitor(app, &workspace, &monitor) {
                Ok(Some(held)) => held,
                _ => return,
            },
        };
        let order = Order {
            trigger: RunTrigger::Schedule,
            slot: Some(slot),
            alone: true,
            timeout_ms: None,
            note: String::new(),
        };
        let begun = match workspace_of(app, &workspace).await {
            Ok(ctx) => begin_held(&ctx, &monitor, order, held).await,
            Err(error) => Err(error),
        };
        match begun {
            Ok(Begun::Running { done, .. }) => match done.await {
                Ok(Ok(point)) if point.outcome == PointOutcome::Slept => continue,
                // The result could not be written, for example a full disk: the log is the only
                // place left to say so.
                Ok(Err(error)) => {
                    app.diary()
                        .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
                    return;
                }
                _ => return,
            },
            Ok(_) => return,
            Err(error) => {
                blocked(app, &workspace, &monitor, slot, error);
                return;
            }
        }
    }
}
