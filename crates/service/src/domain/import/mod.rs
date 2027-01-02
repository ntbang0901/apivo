//! Imports other apps' data and API description documents into the workspace.
//!
//! `read` turns sources into a plan the user previews, `apply` writes it, `undo` restores
//! everything. Only `apply` and `undo` change the workspace.

mod apply;
mod env_file;
mod find;
mod journal;
mod view;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use apivo_exchange::{Format, OptionSpec};
use apivo_shared::import::{
    Stop, environment_variables, formats,
    gather::{self, ImportSource},
    git,
    plan::{Plan, Row},
    web,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

pub(crate) use env_file::watch;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::agent::download_guard,
    network,
    route::{Nothing, Route},
    space::lock,
};
use journal::Done;
use view::{ImportFile, ImportPlan};

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
        Route::new("import.formats", list_formats),
        Route::new("import.read", read),
        Route::new("import.options", options),
        Route::new("import.apply", apply::apply),
        Route::new("import.undo", apply::undo),
        Route::new("import.close", close),
        Route::new("import.find", find::find),
        Route::new("import.address", address),
        Route::new("import.branches", branches),
        Route::new("import.probe", probe),
    ];
    routes.extend(env_file::routes());
    routes
}

#[derive(Deserialize, TS)]
struct AddressText {
    text: String,
}

/// The part of a repository address the user may change before cloning.
#[derive(Serialize, TS)]
struct RepoAddress {
    branch: String,
    folder: String,
}

/// `null` when the text is not a repository address. Only reads the text, no network.
async fn address(_: Ctx, params: AddressText) -> Result<Option<RepoAddress>, ApiError> {
    Ok(match web::address(params.text.trim()) {
        Some(web::Address::Repo(repo)) => Some(RepoAddress {
            branch: repo.branch,
            folder: repo.inside,
        }),
        _ => None,
    })
}

#[derive(Serialize, TS)]
struct RepoBranches {
    /// The branch cloned when none is chosen.
    default: Option<String>,
    branches: Vec<String>,
}

async fn branches(_: Ctx, params: AddressText) -> Result<RepoBranches, ApiError> {
    let repo = match web::address(params.text.trim()) {
        Some(web::Address::Repo(repo)) => repo,
        _ => return Err(ApiError::invalid("this is not a Git repository URL")),
    };
    let found = tokio::task::spawn_blocking(move || git::branches(&repo.url, &Stop::default()))
        .await?
        .map_err(ApiError::refused)?;
    Ok(RepoBranches {
        default: found.default,
        branches: found.branches,
    })
}

/// Branches of an address that does not read as a repository, such as a self-hosted Git server.
/// `null` when it is not one.
async fn probe(_: Ctx, params: AddressText) -> Result<Option<RepoBranches>, ApiError> {
    let Some(repo) = web::may_be_repo(params.text.trim()) else {
        return Ok(None);
    };
    let found =
        tokio::task::spawn_blocking(move || git::probe(&repo.url, &Stop::default())).await?;
    Ok(found.map(|found| RepoBranches {
        default: found.default,
        branches: found.branches,
    }))
}

/// Open imports and finished ones still undoable.
#[derive(Default)]
pub(crate) struct Imports {
    /// Newest last.
    plans: Mutex<Vec<(String, Arc<Plan>)>>,
    reading: Mutex<HashMap<String, Arc<Stop>>>,
    done: Mutex<Vec<(String, Done)>>,
}

/// Recent imports that can still be undone.
const REMEMBERED: usize = 20;
/// A closed or reloaded window cannot say it dropped the import, and each plan holds whole files.
const OPEN_PLANS: usize = 4;

impl Imports {
    fn plan(&self, id: &str, space: &str) -> Result<Arc<Plan>, ApiError> {
        find_plan(&lock(&self.plans), id, space).map(|(_, plan)| plan)
    }

    fn keep(&self, id: String, plan: Arc<Plan>) {
        let mut plans = lock(&self.plans);
        plans.retain(|(known, _)| *known != id);
        plans.push((id, plan));
        let extra = plans.len().saturating_sub(OPEN_PLANS);
        plans.drain(..extra);
    }

    /// Taken out, so clicking import twice does not import twice.
    fn take(&self, id: &str, space: &str) -> Result<Arc<Plan>, ApiError> {
        let mut plans = lock(&self.plans);
        let (at, _) = find_plan(&plans, id, space)?;
        Ok(plans.remove(at).1)
    }

    /// Replaces one row of the current plan. Other rows may have been reread meanwhile.
    fn put_row(&self, id: &str, space: &str, row: Row) -> Result<Arc<Plan>, ApiError> {
        let mut plans = lock(&self.plans);
        let (at, plan) = find_plan(&plans, id, space)?;
        plans[at].1 = Arc::new(plan.with_row(row)?);
        Ok(plans[at].1.clone())
    }

    fn remember(&self, id: String, done: Done) {
        let mut all = lock(&self.done);
        all.retain(|(known, _)| *known != id);
        all.push((id, done));
        let extra = all.len().saturating_sub(REMEMBERED);
        all.drain(..extra);
    }

    fn forget(&self, id: &str) {
        lock(&self.plans).retain(|(known, _)| known != id);
    }

    fn take_done(&self, id: &str, space: &str) -> Result<Done, ApiError> {
        let mut all = lock(&self.done);
        let at = all
            .iter()
            .position(|(known, done)| known == id && done.space == space)
            .ok_or_else(|| ApiError::not_found("there is nothing left to undo for this import"))?;
        let (_, done) = &all[at];
        if all[at + 1..].iter().any(|(_, later)| later.replaced(done)) {
            return Err(ApiError::refused(
                "a later import replaced what this one brought in. Undo the later import first",
            ));
        }
        Ok(all.remove(at).1)
    }

    /// Opening again with the same `id` drops the previous read, since the user changed their mind.
    fn start(&self, id: &str) -> Arc<Stop> {
        let stop = Arc::new(Stop::default());
        if let Some(previous) = lock(&self.reading).insert(id.to_owned(), stop.clone()) {
            previous.stop();
        }
        stop
    }

    fn finish(&self, id: &str, stop: &Arc<Stop>) {
        let mut reading = lock(&self.reading);
        if reading
            .get(id)
            .is_some_and(|current| Arc::ptr_eq(current, stop))
        {
            reading.remove(id);
        }
    }
}

fn find_plan(
    plans: &[(String, Arc<Plan>)],
    id: &str,
    space: &str,
) -> Result<(usize, Arc<Plan>), ApiError> {
    let at = plans
        .iter()
        .position(|(known, plan)| known == id && plan.space == space)
        .ok_or_else(|| ApiError::not_found("this import is closed; choose the file again"))?;
    Ok((at, plans[at].1.clone()))
}

/// An importable format and the options the user has.
#[derive(Serialize, TS)]
struct FormatInfo {
    id: &'static str,
    name: &'static str,
    options: &'static [OptionSpec],
}

async fn list_formats(_: Ctx, _: Nothing) -> Result<Vec<FormatInfo>, ApiError> {
    let info = |format: &dyn Format| FormatInfo {
        id: format.id(),
        name: format.name(),
        options: format.options(),
    };
    let mut listed: Vec<FormatInfo> = formats().map(info).collect();
    listed.sort_by_key(|one| reading_rank(one.id));
    Ok(listed)
}

/// The order for people: Postman, then other apps, then specification documents. Detection follows
/// the order of `formats`, most specific first, so leave that one alone.
fn reading_rank(id: &str) -> u8 {
    let is_spec = apivo_spec::formats().iter().any(|one| one.id() == id);
    match id {
        "postman" => 0,
        _ if id.starts_with("postman") => 1,
        _ if is_spec => 3,
        _ => 2,
    }
}

#[derive(Deserialize, TS)]
struct ReadSources {
    /// Set by the UI, to cancel while still reading.
    id: String,
    sources: Vec<ImportSource>,
}

async fn read(ctx: Ctx, params: ReadSources) -> Result<ImportPlan, ApiError> {
    let space = ctx.space()?.id.clone();
    let imports = ctx.app.imports();
    let stop = imports.start(&params.id);
    let before = imports.plan(&params.id, &space).ok();
    let work = async {
        let connect = || downloader(&ctx);
        let gathered = gather::gather(&connect, params.sources, &stop).await?;
        let names = ctx.files(|files| Ok(environment_variables(files))).await?;
        let flag = stop.clone();
        let read = move || Plan::read(space, names, gathered, before.as_deref(), &flag);
        Ok::<_, ApiError>(tokio::task::spawn_blocking(read).await??)
    };
    let plan = tokio::select! {
        biased;
        () = stop.stopped() => Err(ApiError::refused("canceled")),
        plan = work => plan,
    };
    imports.finish(&params.id, &stop);
    let plan = Arc::new(plan?);
    imports.keep(params.id, plan.clone());
    ctx.files(move |files| Ok(view::plan(&plan, files))).await
}

#[derive(Deserialize, TS)]
struct ChooseOptions {
    id: String,
    file: String,
    #[ts(type = "Record<string, JsonValue>")]
    options: Map<String, Value>,
}

/// Reads one file again with other options.
async fn options(ctx: Ctx, params: ChooseOptions) -> Result<ImportFile, ApiError> {
    let space = ctx.space()?.id.clone();
    let imports = ctx.app.imports();
    let plan = imports.plan(&params.id, &space)?;
    let file = params.file.clone();
    let row = tokio::task::spawn_blocking(move || plan.reread(&file, params.options)).await??;
    let next = imports.put_row(&params.id, &space, row)?;
    ctx.files(move |files| Ok(view::one(&next, &params.file, files)))
        .await?
        .ok_or_else(|| ApiError::not_found("this file is no longer part of the import"))
}

#[derive(Deserialize, TS)]
struct ImportId {
    id: String,
}

/// Cancels the reading and drops the plan from memory.
async fn close(ctx: Ctx, params: ImportId) -> Result<(), ApiError> {
    let imports = ctx.app.imports();
    if let Some(stop) = lock(&imports.reading).remove(&params.id) {
        stop.stop();
    }
    imports.forget(&params.id);
    Ok(())
}

/// Downloads use the user's network settings.
pub(crate) fn downloader(
    ctx: &Ctx,
) -> Result<Result<web::Downloader, String>, apivo_shared::Error> {
    let settings = ctx.app.settings();
    let client = network::client(&ctx.app, &settings)
        .map_err(|error| apivo_shared::Error::refused(error.message))?;
    let verify = settings.send.verify_tls.unwrap_or(true);
    let downloader = web::Downloader::new(client, verify);
    Ok(downloader.map(|one| one.guarded(download_guard(ctx))))
}
