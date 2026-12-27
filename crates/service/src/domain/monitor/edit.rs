//! Tạo, sửa, xóa, bật tắt và liệt kê monitor.

use std::{collections::HashMap, path::Path};

use s1post_local::{MonitorRow, PointFilter, RunRecord, now};
use s1post_monitor::{Schedule as Cron, local_timezone};
use s1post_store::{MonitorDoc, MonitorEntry, Schedule, parse_monitor};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    points::MonitorPoint,
    run::{self, MonitorId},
    vault,
};
use crate::{ApiError, AppEvent, ctx::Ctx, domain::run::result::RunState};

/// Số lượt tới được tính trước cho người đang soạn lịch.
const AHEAD: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum MonitorHealth {
    /// Chưa có lượt nào nói được gì.
    #[default]
    Unknown,
    Healthy,
    Unhealthy,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct MonitorSummary {
    id: String,
    name: String,
    description: String,
    /// Đường dẫn file tính từ thư mục workspace. Rỗng khi monitor đã xóa.
    path: String,
    targets: Vec<String>,
    environment: Option<String>,
    schedule: Schedule,
    /// Chạy theo lịch trên máy này.
    enabled: bool,
    health: MonitorHealth,
    /// Số lượt hỏng liền nhau tính tới lượt mới nhất.
    failures: u32,
    last: Option<MonitorPoint>,
    /// Mốc giờ kế tiếp theo lịch, khi đang bật.
    next_at: Option<i64>,
    running: bool,
    /// Vì sao monitor không chạy được theo lịch: file hỏng hay lịch sai.
    problem: Option<String>,
    removed_at: Option<i64>,
}

fn summary(
    ctx: &Ctx,
    entry: &MonitorEntry,
    row: Option<&MonitorRow>,
) -> Result<MonitorSummary, ApiError> {
    let space = ctx.space()?;
    let db = ctx.db();
    let doc = &entry.doc;
    let newest = PointFilter {
        limit: Some(1),
        ..PointFilter::default()
    };
    let last = db.points(&space.id, &entry.id, &newest)?.into_iter().next();
    let running = db
        .monitor_runs(&space.id, &entry.id, 1)?
        .first()
        .is_some_and(|run: &RunRecord| run.state == RunState::Running.name());
    let removed_at = row.and_then(|row| row.removed_at);
    let enabled = removed_at.is_none() && row.is_some_and(|row| row.enabled);
    let mut problem = entry.problem.as_ref().map(|problem| match problem.line {
        Some(line) => format!("dòng {line}: {}", problem.message),
        None => problem.message.clone(),
    });
    let mut next_at = None;
    let cron = doc.schedule.cron.trim();
    if !cron.is_empty() && problem.is_none() {
        match Cron::parse(cron, &doc.schedule.timezone) {
            Ok(cron) if enabled => next_at = cron.next(now(), 1).first().copied(),
            Ok(_) => {}
            Err(error) => problem = Some(error.to_string()),
        }
    }
    let health = match row.map(|row| row.health.as_str()) {
        Some("healthy") => MonitorHealth::Healthy,
        Some("unhealthy") => MonitorHealth::Unhealthy,
        _ => MonitorHealth::Unknown,
    };
    let path = entry.path.strip_prefix(&space.root).unwrap_or(&entry.path);
    Ok(MonitorSummary {
        id: entry.id.clone(),
        name: doc.name.clone(),
        description: doc.description.clone(),
        path: path.to_string_lossy().into_owned(),
        targets: doc.targets.clone(),
        environment: doc.run.environment.clone().filter(|id| !id.is_empty()),
        schedule: doc.schedule.clone(),
        enabled,
        health,
        failures: row.map_or(0, |row| row.failures),
        last: last.map(MonitorPoint::read),
        next_at,
        running,
        problem,
        removed_at,
    })
}

async fn found(ctx: &Ctx, id: &str) -> Result<MonitorEntry, ApiError> {
    let id = id.to_owned();
    ctx.files(move |files| files.monitor(&id).cloned())
        .await
        .map_err(|error| match error.code {
            crate::ErrorCode::NotFound => ApiError::not_found("monitor này không còn nữa"),
            _ => error,
        })
}

async fn summary_of(ctx: &Ctx, id: &str) -> Result<MonitorSummary, ApiError> {
    let entry = found(ctx, id).await?;
    ctx.blocking(move |ctx| {
        let row = ctx.db().monitor_row(&ctx.space()?.id, &entry.id)?;
        summary(ctx, &entry, row.as_ref())
    })
    .await
}

/// Monitor còn file đứng trước theo tên, rồi tới những cái đã xóa còn khôi phục được.
pub(super) async fn list(
    ctx: Ctx,
    _: crate::route::Nothing,
) -> Result<Vec<MonitorSummary>, ApiError> {
    let entries = ctx.files(|files| Ok(files.monitors().to_vec())).await?;
    ctx.blocking(move |ctx| {
        let space = ctx.space()?;
        let rows = ctx.db().monitor_rows(&space.id)?;
        let rows: HashMap<&str, &MonitorRow> =
            rows.iter().map(|row| (row.monitor.as_str(), row)).collect();
        let mut all = vec![];
        for entry in &entries {
            all.push(summary(ctx, entry, rows.get(entry.id.as_str()).copied())?);
        }
        for row in rows.values() {
            let Some(text) = &row.removed else { continue };
            if entries.iter().any(|entry| entry.id == row.monitor) {
                continue;
            }
            let entry = removed_entry(&space.root, row, text);
            all.push(summary(ctx, &entry, Some(row))?);
        }
        all.sort_by_key(|one| (one.removed_at.is_some(), one.name.to_lowercase()));
        Ok(all)
    })
    .await
}

fn removed_entry(root: &Path, row: &MonitorRow, text: &str) -> MonitorEntry {
    let place = Path::new(row.removed_path.as_deref().unwrap_or_default());
    let mut doc = parse_monitor(text);
    if doc.name.is_empty() {
        let stem = place.file_stem().unwrap_or_default();
        doc.name = stem.to_string_lossy().into_owned();
    }
    MonitorEntry {
        id: row.monitor.clone(),
        path: root.to_owned(),
        doc: doc.into(),
        revision: String::new(),
        problem: None,
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct MonitorFile {
    summary: MonitorSummary,
    doc: MonitorDoc,
    /// Đưa lại khi lưu, để không đè lên sửa đổi từ bên ngoài.
    revision: String,
    /// Mục trong két monitor được giữ bản chép.
    vault_copies: Vec<String>,
}

pub(super) async fn read(ctx: Ctx, params: MonitorId) -> Result<MonitorFile, ApiError> {
    let entry = found(&ctx, &params.id).await?;
    ctx.blocking(move |ctx| {
        let row = ctx.db().monitor_row(&ctx.space()?.id, &entry.id)?;
        Ok(MonitorFile {
            summary: summary(ctx, &entry, row.as_ref())?,
            vault_copies: vault::names(ctx, &entry.id)?,
            revision: entry.revision.clone(),
            doc: (*entry.doc).clone(),
        })
    })
    .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct SaveMonitor {
    /// Trống là tạo mới.
    id: Option<String>,
    doc: MonitorDoc,
    revision: Option<String>,
    /// Bật trên máy này. Monitor mới mà không nói thì bật.
    enable: Option<bool>,
    /// `true` là chỉ chạy những request đang có, `false` là luôn theo collection. Không nói thì chỉ
    /// chốt khi người dùng tự xếp thứ tự.
    pin: Option<bool>,
}

fn invalid_schedule(schedule: &Schedule) -> Option<String> {
    let cron = schedule.cron.trim();
    let tried = if cron.is_empty() { "* * * * *" } else { cron };
    match Cron::parse(tried, &schedule.timezone) {
        Err(error) => Some(error.to_string()),
        Ok(parsed) if !cron.is_empty() && parsed.next(now(), 1).is_empty() => {
            Some("lịch này không bao giờ tới lượt".into())
        }
        Ok(_) => None,
    }
}

async fn check_schedule(schedule: &Schedule) -> Result<(), ApiError> {
    let schedule = schedule.clone();
    // Lịch không bao giờ tới lượt phải dò rất lâu mới biết.
    match tokio::task::spawn_blocking(move || invalid_schedule(&schedule)).await? {
        Some(why) => Err(ApiError::invalid(why)),
        None => Ok(()),
    }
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
        return Err(ApiError::invalid("monitor cần có tên"));
    }
    if doc.targets.is_empty() {
        return Err(ApiError::invalid(
            "chọn ít nhất một collection, folder hay request cho monitor chạy",
        ));
    }
    doc.schedule.cron = doc.schedule.cron.trim().to_owned();
    // Ghi hẳn múi giờ ra file, để máy khác mở cùng workspace chạy đúng giờ đó.
    if id.is_none() && doc.schedule.timezone.is_empty() {
        doc.schedule.timezone = local_timezone();
    }
    check_schedule(&doc.schedule).await?;
    let targets = doc.targets.clone();
    let requests = ctx
        .files(move |files| {
            for target in &targets {
                files.get(target)?;
            }
            Ok(run::requests_of(files, &targets))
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
            .is_some_and(|row| row.enabled),
    };
    switch(&ctx, &id, on, &schedule).await?;
    summary_of(&ctx, &id).await
}

async fn switch(ctx: &Ctx, id: &str, on: bool, schedule: &str) -> Result<(), ApiError> {
    let space = ctx.space()?.clone();
    if on {
        let root = space.root.display().to_string();
        let row = ctx.db().workspace(&space.id)?;
        // Đồng hồ tìm workspace qua đường dẫn này. Ghi đè khi không cần thì làm đảo danh sách gần đây.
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

/// File bị xóa, nội dung nằm trong máy để khôi phục được trong hạn của thùng rác.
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
            // Git đã đưa file về trước rồi.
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
    /// Rỗng là múi giờ của máy.
    timezone: String,
}

/// Những mốc giờ tới của một lịch đang soạn.
pub(super) async fn next(_: Ctx, params: NextRuns) -> Result<Vec<i64>, ApiError> {
    tokio::task::spawn_blocking(move || {
        let found = Cron::parse(params.cron.trim(), &params.timezone)
            .map_err(|error| ApiError::invalid(error.to_string()))?
            .next(now(), AHEAD);
        match found.is_empty() {
            true => Err(ApiError::invalid("lịch này không bao giờ tới lượt")),
            false => Ok(found),
        }
    })
    .await?
}

#[derive(Serialize, TS)]
pub(super) struct ChangedRequest {
    id: String,
    /// Rỗng khi request đã xóa và không còn trong thùng rác.
    name: String,
    method: String,
    /// Tên collection, rồi tới các folder.
    path: Vec<String>,
}

/// Collection đã khác đi thế nào so với lúc người dùng chốt danh sách request.
#[derive(Default, Serialize, TS)]
pub(super) struct MonitorChanges {
    /// Request mới, monitor chưa chạy.
    added: Vec<ChangedRequest>,
    /// Request không còn nữa.
    removed: Vec<ChangedRequest>,
}

pub(super) async fn changes(ctx: Ctx, params: MonitorId) -> Result<MonitorChanges, ApiError> {
    let doc = found(&ctx, &params.id).await?.doc;
    if doc.known.is_empty() {
        return Ok(MonitorChanges::default());
    }
    let (added, gone) = ctx
        .files(move |files| {
            let added = run::requests_of(files, &doc.targets)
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

/// Tên các request monitor đang chạy, theo ID.
pub(super) async fn names(ctx: &Ctx, monitor: &str) -> Result<HashMap<String, String>, ApiError> {
    let id = monitor.to_owned();
    ctx.files(move |files| {
        let targets = match files.monitor(&id) {
            Ok(entry) => entry.doc.targets.clone(),
            Err(_) => vec![],
        };
        Ok(run::requests_of(files, &targets)
            .into_iter()
            .map(|request| (request.id, request.name))
            .collect())
    })
    .await
}
