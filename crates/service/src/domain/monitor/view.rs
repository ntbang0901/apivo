//! Monitor như người dùng thấy: danh sách và từng cái.

use std::{collections::HashMap, path::Path};

use s1post_local::{MonitorRow, PointFilter, RunRecord, now};
use s1post_monitor::Schedule as Cron;
use s1post_store::{MonitorDoc, MonitorEntry, Schedule, parse_monitor};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{points::MonitorPoint, run::MonitorId, vault};
use crate::{ApiError, ctx::Ctx, domain::run::result::RunState};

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
    let mut problem = entry
        .problem
        .as_ref()
        .map(|problem| match (problem.line, problem.column) {
            (Some(line), Some(column)) => format!("dòng {line}, cột {column}: {}", problem.message),
            (Some(line), None) => format!("dòng {line}: {}", problem.message),
            (None, _) => problem.message.clone(),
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

pub(super) async fn found(ctx: &Ctx, id: &str) -> Result<MonitorEntry, ApiError> {
    let id = id.to_owned();
    ctx.files(move |files| files.monitor(&id).cloned())
        .await
        .map_err(|error| match error.code {
            crate::ErrorCode::NotFound => ApiError::not_found("monitor này không còn nữa"),
            _ => error,
        })
}

pub(super) async fn summary_of(ctx: &Ctx, id: &str) -> Result<MonitorSummary, ApiError> {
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
