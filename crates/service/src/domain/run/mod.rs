//! Runs whole collections, many requests and iterations, and reviews past runs.

mod command;
mod compare;
mod course;
mod data;
mod drive;
mod export;
mod import;
mod live;
mod mocked;
mod past;
mod record;
pub(crate) mod result;
pub(crate) mod start;
pub(crate) mod tally;
mod writer;

pub(crate) use data::rows as data_rows;
pub(crate) use past::{detail, each_row};
pub(crate) use start::{By, Planned, StartRun, launch, preview};

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use serde::Deserialize;
use tokio::sync::Notify;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route, space::lock};

pub(crate) fn routes() -> Vec<Route> {
    let own = vec![
        Route::new("run.questions", start::questions),
        Route::new("run.size", start::size),
        Route::new("run.start", start::start),
        Route::new("run.stop", stop),
        Route::new("run.data", data::read),
        Route::new("run.command", command::show),
        Route::new("run.compare", compare::compare),
        Route::new("run.export", export::export),
        Route::new("run.import", import::import),
    ];
    own.into_iter().chain(past::routes()).collect()
}

/// Runs in progress. They belong to the app, not a window: closing and reopening the workspace can
/// still stop them.
#[derive(Default)]
pub(crate) struct Runs(Mutex<HashMap<i64, Active>>);

struct Active {
    workspace: String,
    stop: Arc<Notify>,
}

impl Runs {
    fn begin(&self, run: i64, workspace: &str) -> Arc<Notify> {
        let stop = Arc::new(Notify::new());
        let active = Active {
            workspace: workspace.to_owned(),
            stop: stop.clone(),
        };
        lock(&self.0).insert(run, active);
        stop
    }

    pub fn finish(&self, run: i64) {
        lock(&self.0).remove(&run);
    }

    fn is_any_of(&self, runs: &[i64]) -> bool {
        let active = lock(&self.0);
        runs.iter().any(|run| active.contains_key(run))
    }

    pub fn is_busy(&self, workspace: &str) -> bool {
        lock(&self.0).values().any(|one| one.workspace == workspace)
    }

    /// `false` when it had already finished.
    fn stop(&self, run: i64, workspace: &str) -> bool {
        let active = lock(&self.0);
        let own = active.get(&run).filter(|one| one.workspace == workspace);
        own.inspect(|active| active.stop.notify_one()).is_some()
    }
}

#[derive(Deserialize, TS)]
struct StopRun {
    run: i64,
}

/// Stops at once, the request being sent included. `false` when the run had already finished.
async fn stop(ctx: Ctx, params: StopRun) -> Result<bool, ApiError> {
    Ok(ctx.app.runs().stop(params.run, &ctx.space()?.id))
}
