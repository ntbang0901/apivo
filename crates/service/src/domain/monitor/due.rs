//! Xét mọi monitor đang bật tại một thời điểm: cái nào tới giờ, cái nào đã lỡ.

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
    /// Mốc giờ sớm nhất sắp tới.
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
        // File đã mất thì không chạy, nhưng những gì máy đã ghi vẫn còn cho tới khi file trở lại.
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

/// Chỉ đọc `monitors/`, không đọc cả workspace.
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
                "cannot find a workspace at {path}. Is the drive mounted, and may the app read that directory?"
            ));
        }
        read_monitors(root).map_err(|error| error.to_string())
    });
    read.await.map_err(|error| error.to_string())?
}

/// Ghi một lượt bị chặn cho mỗi chuỗi lần hỏng cùng lý do, không phải mỗi lần thức dậy.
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

/// Bỏ qua những mốc đã tới khi không biết phải chạy gì, theo lịch máy đã nhớ. Để lại thì lúc file dùng
/// được, chúng bị kể là lỡ vì máy tắt. `true` khi có mốc vừa bị bỏ qua.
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

/// Mỗi mốc giờ không đọc được file thì nói ra, nhưng cùng một lý do liền nhau chỉ nói một lần.
fn unreadable(app: &App, row: &MonitorRow, why: &str, at: i64) -> Result<(), ApiError> {
    match pass_by(app, row, at)? {
        true => record_once(app, row, at, why.to_owned()),
        false => Ok(()),
    }
}

/// Lần chạy còn ghi "đang chạy" mà khóa của monitor không ai giữ là của một tiến trình đã chết.
fn recover(app: &App) -> Result<(), ApiError> {
    for (workspace, monitor) in app.db().running_monitors()? {
        if let Some(_held) = locks::of_monitor(app, &workspace, &monitor)? {
            close_dead(app, &workspace, &monitor)?;
        }
    }
    Ok(())
}
