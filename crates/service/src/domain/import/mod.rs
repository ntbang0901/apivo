//! Nhập dữ liệu của app khác và tài liệu mô tả API vào workspace.
//!
//! `read` đọc nguồn thành một bản kế hoạch để người dùng xem trước, `apply` ghi vào workspace,
//! `undo` đưa mọi thứ về như trước khi ghi. Chỉ `apply` và `undo` mới sửa workspace.

mod apply;
mod env_file;
mod find;
mod journal;
mod view;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use s1post_exchange::{Format, OptionSpec};
use s1post_shared::import::{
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

/// Phần của một địa chỉ repo mà người dùng được đổi trước khi chép.
#[derive(Serialize, TS)]
struct RepoAddress {
    branch: String,
    folder: String,
}

/// `null` khi chữ này không phải địa chỉ repo. Chỉ đọc chữ, không gọi mạng.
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
    /// Nhánh được chép khi không chọn gì.
    default: Option<String>,
    branches: Vec<String>,
}

async fn branches(_: Ctx, params: AddressText) -> Result<RepoBranches, ApiError> {
    let repo = match web::address(params.text.trim()) {
        Some(web::Address::Repo(repo)) => repo,
        _ => return Err(ApiError::invalid("this is not a Git repository address")),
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

/// Các lần nhập đang mở và những lần vừa xong còn hoàn tác được.
#[derive(Default)]
pub(crate) struct Imports {
    /// Bản mới nhất đứng cuối.
    plans: Mutex<Vec<(String, Arc<Plan>)>>,
    reading: Mutex<HashMap<String, Arc<Stop>>>,
    done: Mutex<Vec<(String, Done)>>,
}

/// Số lần nhập gần nhất còn hoàn tác được.
const REMEMBERED: usize = 20;
/// Cửa sổ bị đóng hay tải lại thì không kịp báo thôi nhập, mà mỗi bản kế hoạch giữ cả nội dung file.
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

    /// Lấy hẳn ra, để bấm nhập hai lần liền nhau không thành nhập hai bản.
    fn take(&self, id: &str, space: &str) -> Result<Arc<Plan>, ApiError> {
        let mut plans = lock(&self.plans);
        let (at, _) = find_plan(&plans, id, space)?;
        Ok(plans.remove(at).1)
    }

    /// Thay một dòng trong bản kế hoạch hiện tại. Các dòng khác có thể vừa được đọc lại cùng lúc.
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

    /// Mở lại với cùng `id` thì lần đọc trước bị bỏ, vì người dùng đã đổi ý.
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

/// Một định dạng nhập được, và những gì người dùng chọn được khi nhập nó.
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
    let is_spec = s1post_spec::formats().iter().any(|one| one.id() == id);
    match id {
        "postman" => 0,
        _ if id.starts_with("postman") => 1,
        _ if is_spec => 3,
        _ => 2,
    }
}

#[derive(Deserialize, TS)]
struct ReadSources {
    /// Do giao diện đặt, để hủy được trong lúc còn đang đọc.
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

/// Đọc lại một file với lựa chọn khác.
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

/// Hủy việc đang đọc và bỏ bản kế hoạch khỏi bộ nhớ.
async fn close(ctx: Ctx, params: ImportId) -> Result<(), ApiError> {
    let imports = ctx.app.imports();
    if let Some(stop) = lock(&imports.reading).remove(&params.id) {
        stop.stop();
    }
    imports.forget(&params.id);
    Ok(())
}

/// Kết nối tải file theo cài đặt mạng của người dùng.
pub(crate) fn downloader(
    ctx: &Ctx,
) -> Result<Result<web::Downloader, String>, s1post_shared::Error> {
    let settings = ctx.app.settings();
    let client = network::client(&ctx.app, &settings)
        .map_err(|error| s1post_shared::Error::refused(error.message))?;
    let verify = settings.send.verify_tls.unwrap_or(true);
    Ok(web::Downloader::new(client, verify))
}
