//! Một monitor tại một thời điểm: có lượt phải chạy không, và việc nhận mốc giờ của lượt đó.

use s1post_core::plural;
use s1post_local::MonitorRow;
use s1post_monitor::Schedule;
use s1post_store::{Missed, MonitorEntry};

use super::{
    after::after,
    due::{pass_by, record_once},
    edit::signature,
    locks,
    points::{MonitorPoint, PointOutcome},
    unreadable_file,
};
use crate::{ApiError, App, domain::trash::DAY, space::lock};

/// Trễ hơn thế này là lượt đã lỡ.
const LATE: i64 = 3 * 60 * 1000;

/// Một lượt phải chạy, khóa của monitor đang được giữ.
pub(super) struct Due {
    pub(super) workspace: String,
    pub(super) monitor: String,
    pub(super) slot: i64,
    pub(super) held: locks::Held,
    /// Đang bật trên máy này, nên mốc giờ phải nhận trong cơ sở dữ liệu.
    enabled: bool,
    /// Những lượt đã lỡ trước mốc này.
    missed: Option<MonitorPoint>,
}

impl Due {
    pub(super) fn key(&self) -> (String, String) {
        (self.workspace.clone(), self.monitor.clone())
    }

    /// Nhận mốc giờ và ghi lại những lượt đã lỡ trước nó. `false` là không còn phải chạy: mốc đã có
    /// nơi nhận, hoặc monitor vừa bị tạm dừng, đổi lịch hay xóa.
    pub(super) fn claim(&mut self, app: &App) -> Result<bool, ApiError> {
        if self.enabled
            && !app
                .db()
                .claim_slot(&self.workspace, &self.monitor, self.slot)?
        {
            return Ok(false);
        }
        if let Some(missed) = self.missed.take() {
            after(app, &self.workspace, &self.monitor, missed)?;
        }
        Ok(true)
    }
}

/// Xét một monitor tại `at`. Trả về lượt phải chạy bây giờ.
pub(super) fn consider(
    app: &App,
    row: &MonitorRow,
    entry: &MonitorEntry,
    at: i64,
    next: &mut Option<i64>,
) -> Result<Option<Due>, ApiError> {
    if let Some(problem) = &entry.problem {
        let why = unreadable_file(problem);
        record_once(
            app,
            row,
            at,
            format!("the monitor file cannot be read: {why}"),
        )?;
        pass_by(app, row, at)?;
        return Ok(None);
    }
    let schedule = &entry.doc.schedule;
    let db = app.db();
    let key = (row.workspace.clone(), row.monitor.clone());
    // Đổi lịch thì tính từ bây giờ, không chạy bù theo lịch mới cho quãng đã qua.
    if row.enabled && row.schedule != signature(schedule) {
        db.follow_schedule(&row.workspace, &row.monitor, &signature(schedule), at)?;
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
    let handled = row.handled.max(row.since);
    // Mốc đang đợi tới phần mình chưa được nhận trong cơ sở dữ liệu nhưng không còn là việc mới.
    let waiting = lock(&app.clock().pending).get(&key).copied();
    let Some(slots) = cron.slots(waiting.map_or(handled, |slot| handled.max(slot)), at) else {
        return Ok(None);
    };
    let Some(held) = locks::of_monitor(app, &row.workspace, &row.monitor)? else {
        lock(&app.clock().waited).insert(key);
        return Ok(None);
    };
    let waited = lock(&app.clock().waited).remove(&key);
    let skips = schedule.missed == Missed::Skip;
    let missed = (slots.count >= 2 || at - slots.last > LATE).then(|| {
        let why = match waited {
            true => "the previous run had not finished",
            false => "the machine was off or asleep, or the app was closed",
        };
        let then = if skips {
            "no catch-up run"
        } else {
            "one catch-up run"
        };
        MonitorPoint {
            at,
            slot: Some(slots.last),
            outcome: PointOutcome::Missed,
            note: format!(
                "missed {} because {why}; {then}",
                plural(slots.count, "run")
            ),
            ..MonitorPoint::default()
        }
    });
    let mut due = Due {
        workspace: row.workspace.clone(),
        monitor: row.monitor.clone(),
        slot: slots.last,
        held,
        enabled: row.enabled,
        missed,
    };
    if !row.enabled {
        lock(&app.clock().extra).insert(key.clone(), slots.last);
    }
    // Không chạy bù thì không có gì phải đợi, nên nhận mốc ngay.
    if skips && due.missed.is_some() {
        due.claim(app)?;
        return Ok(None);
    }
    lock(&app.clock().pending).insert(key, slots.last);
    Ok(Some(due))
}
