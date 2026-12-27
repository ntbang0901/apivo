//! Tạo, sửa, xóa và bật tắt monitor.

use s1post_local::now;
use s1post_monitor::{Schedule as Cron, local_timezone};
use s1post_store::{MonitorDoc, Schedule};
use serde::Deserialize;
use ts_rs::TS;

use super::{
    config,
    run::MonitorId,
    view::{MonitorSummary, found, summary_of},
};
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Số lượt tới được tính trước cho người đang soạn lịch.
const AHEAD: usize = 5;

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
