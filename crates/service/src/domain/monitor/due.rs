//! Xét mọi monitor đang bật tại một thời điểm: cái nào tới giờ, cái nào đã lỡ.

use std::collections::HashMap;

use s1post_local::{MonitorRow, PointFilter};
use s1post_monitor::Schedule;
use s1post_store::{Missed, MonitorEntry, Workspace, read_monitors};
use tokio::task::JoinHandle;

use super::{
    after::after,
    edit::signature,
    locks,
    points::{MonitorPoint, PointOutcome},
    run::close_dead,
    scheduled::run_due,
};
use crate::{ApiError, App, domain::trash::DAY, space::lock};

/// Trễ hơn thế này là lượt đã lỡ.
const LATE: i64 = 3 * 60 * 1000;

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
        app.db().purge_monitors(at - days * DAY)?;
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
        let Some(entry) = entry else { continue };
        if let Some(due) = one(app, &row, entry, at, &mut pass.next)? {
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
    let path = row.ok_or("app không còn nhớ workspace này")?.path;
    let read = tokio::task::spawn_blocking(move || {
        let root = std::path::Path::new(&path);
        if !Workspace::is_workspace(root) {
            return Err(format!(
                "không thấy workspace ở {path}. Ổ đĩa đã gắn chưa, hoặc hệ điều hành đã cho app đọc thư mục đó chưa?"
            ));
        }
        read_monitors(root).map_err(|error| error.to_string())
    });
    read.await.map_err(|error| error.to_string())?
}

/// Ghi một lượt bị chặn cho mỗi chuỗi lần hỏng cùng lý do, không phải mỗi lần thức dậy.
fn record_once(app: &App, row: &MonitorRow, at: i64, note: String) -> Result<(), ApiError> {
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

/// Không đọc được file thì theo lịch máy đã nhớ, để mỗi mốc giờ lỡ được nói ra một lần.
fn unreadable(app: &App, row: &MonitorRow, why: &str, at: i64) -> Result<(), ApiError> {
    let due = row
        .schedule
        .split_once('|')
        .and_then(|(cron, zone)| Schedule::parse(cron, zone).ok())
        .and_then(|cron| cron.slots(row.handled.max(row.since), at));
    match due {
        Some(slots)
            if app
                .db()
                .claim_slot(&row.workspace, &row.monitor, slots.last)? =>
        {
            record_once(app, row, at, why.to_owned())
        }
        _ => Ok(()),
    }
}

pub(super) struct Due {
    pub(super) workspace: String,
    pub(super) monitor: String,
    pub(super) slot: i64,
    pub(super) held: locks::Held,
}

/// Xét một monitor tại `at`. Trả về lượt phải chạy bây giờ.
fn one(
    app: &App,
    row: &MonitorRow,
    entry: &MonitorEntry,
    at: i64,
    next: &mut Option<i64>,
) -> Result<Option<Due>, ApiError> {
    if let Some(problem) = &entry.problem {
        let note = format!("file của monitor không đọc được: {}", problem.message);
        record_once(app, row, at, note)?;
        return Ok(None);
    }
    let schedule = &entry.doc.schedule;
    let db = app.db();
    let key = (row.workspace.clone(), row.monitor.clone());
    // Đổi lịch thì tính từ bây giờ, không chạy bù theo lịch mới cho quãng đã qua.
    if row.enabled && row.schedule != signature(schedule) {
        db.enable_monitor(&row.workspace, &row.monitor, true, &signature(schedule), at)?;
        return Ok(None);
    }
    let cron = schedule.cron.trim();
    if cron.is_empty() {
        return Ok(None);
    }
    let cron = match Schedule::parse(cron, &schedule.timezone) {
        Ok(cron) => cron,
        Err(error) => {
            record_once(app, row, at, error.to_string())?;
            return Ok(None);
        }
    };
    let soonest = cron.next(at, 1).first().copied();
    *next = [*next, soonest].into_iter().flatten().min();
    if row.handled > at + DAY {
        db.rewind_slot(&row.workspace, &row.monitor, at)?;
        return Ok(None);
    }
    let Some(slots) = cron.slots(row.handled.max(row.since), at) else {
        return Ok(None);
    };
    let Some(held) = locks::of_monitor(app, &row.workspace, &row.monitor)? else {
        lock(&app.clock().waited).insert(key);
        return Ok(None);
    };
    if row.enabled {
        if !db.claim_slot(&row.workspace, &row.monitor, slots.last)? {
            return Ok(None);
        }
    } else {
        lock(&app.clock().extra).insert(key.clone(), slots.last);
    }
    let waited = lock(&app.clock().waited).remove(&key);
    if slots.count >= 2 || at - slots.last > LATE {
        let why = match waited {
            true => "lượt trước chạy chưa xong",
            false => "máy tắt, ngủ hoặc app không mở",
        };
        let skips = schedule.missed == Missed::Skip;
        let then = if skips {
            "không chạy bù"
        } else {
            "chạy bù một lần"
        };
        let point = MonitorPoint {
            at,
            slot: Some(slots.last),
            outcome: PointOutcome::Missed,
            note: format!("lỡ {} lượt vì {why}; {then}", slots.count),
            ..MonitorPoint::default()
        };
        after(app, &row.workspace, &row.monitor, point)?;
        if skips {
            return Ok(None);
        }
    }
    Ok(Some(Due {
        workspace: row.workspace.clone(),
        monitor: row.monitor.clone(),
        slot: slots.last,
        held,
    }))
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
