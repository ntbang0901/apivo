//! Nhập dữ liệu của app khác và tài liệu mô tả API vào workspace.
//!
//! `read` đọc nguồn thành một bản kế hoạch để người dùng xem trước, `apply` ghi vào workspace,
//! `undo` đưa mọi thứ về như trước khi ghi. Chỉ `apply` và `undo` mới sửa workspace.

mod apply;
mod archive;
mod diagnose;
mod env_file;
mod files;
mod find;
mod gather;
mod git;
mod journal;
mod note;
mod page;
mod plan;
mod view;
pub(crate) mod web;

pub(crate) use web::Downloader;

use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use s1post_exchange::{Format, OptionSpec};
use s1post_store::{Doc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::Notify;
use ts_rs::TS;

pub(crate) use env_file::watch;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
    space::lock,
};
use gather::ImportSource;
use journal::Done;
use plan::{Plan, Row};
use view::{ImportFile, ImportPlan};

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
        Route::new("import.formats", formats),
        Route::new("import.read", read),
        Route::new("import.options", options),
        Route::new("import.apply", apply::apply),
        Route::new("import.undo", apply::undo),
        Route::new("import.close", close),
        Route::new("import.find", find::find),
        Route::new("import.address", address),
        Route::new("import.branches", branches),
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
        _ => return Err(ApiError::invalid("đây không phải địa chỉ repo Git")),
    };
    let found = tokio::task::spawn_blocking(move || git::branches(&repo.url, &Stop::default()))
        .await?
        .map_err(ApiError::refused)?;
    Ok(RepoBranches {
        default: found.default,
        branches: found.branches,
    })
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
            .ok_or_else(|| ApiError::not_found("không còn gì để hoàn tác cho lần nhập này"))?;
        let (_, done) = &all[at];
        if all[at + 1..].iter().any(|(_, later)| later.replaced(done)) {
            return Err(ApiError::refused(
                "lần nhập sau đã thay những gì lần này nhập vào. Hãy hoàn tác lần nhập sau trước",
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
        .ok_or_else(|| ApiError::not_found("lần nhập này đã đóng; hãy chọn lại file"))?;
    Ok((at, plans[at].1.clone()))
}

/// Lệnh dừng cho cả phần chờ mạng lẫn phần đang đọc ở luồng riêng.
#[derive(Default)]
struct Stop {
    flag: AtomicBool,
    signal: Notify,
}

impl Stop {
    fn stop(&self) {
        self.flag.store(true, Ordering::Relaxed);
        self.signal.notify_one();
    }

    fn is_stopped(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }
}

fn all() -> impl Iterator<Item = &'static dyn Format> {
    let known = [s1post_exchange::formats(), s1post_spec::formats()];
    known.into_iter().flatten().copied()
}

/// Một định dạng nhập được, và những gì người dùng chọn được khi nhập nó.
#[derive(Serialize, TS)]
struct FormatInfo {
    id: &'static str,
    name: &'static str,
    options: &'static [OptionSpec],
}

async fn formats(_: Ctx, _: Nothing) -> Result<Vec<FormatInfo>, ApiError> {
    let info = |format: &dyn Format| FormatInfo {
        id: format.id(),
        name: format.name(),
        options: format.options(),
    };
    Ok(all().map(info).collect())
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
        let gathered = gather::gather(&ctx, params.sources, &stop).await?;
        let names = ctx.files(|files| Ok(environment_variables(files))).await?;
        let flag = stop.clone();
        let read = move || Plan::read(space, names, gathered, before.as_deref(), &flag);
        tokio::task::spawn_blocking(read).await?
    };
    let plan = tokio::select! {
        biased;
        () = stop.signal.notified() => Err(ApiError::refused("đã hủy")),
        plan = work => plan,
    };
    imports.finish(&params.id, &stop);
    let plan = Arc::new(plan?);
    imports.keep(params.id, plan.clone());
    ctx.files(move |files| Ok(view::plan(&plan, files))).await
}

fn environment_variables(files: &Workspace) -> BTreeSet<String> {
    let entries = files
        .environments()
        .iter()
        .filter_map(|id| files.get(id).ok());
    let variables = entries.filter_map(|entry| match entry.doc.as_ref() {
        Doc::Environment(doc) => Some(&doc.variables),
        _ => None,
    });
    variables.flatten().map(|one| one.name.clone()).collect()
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
        .ok_or_else(|| ApiError::not_found("file này không còn trong lần nhập"))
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
