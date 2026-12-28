//! One monitor at one time: is a run due, and claiming its slot.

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

/// Later than this means the run was missed.
const LATE: i64 = 3 * 60 * 1000;

/// A due run, with the monitor lock held.
pub(super) struct Due {
    pub(super) workspace: String,
    pub(super) monitor: String,
    pub(super) slot: i64,
    pub(super) held: locks::Held,
    /// Enabled on this machine, so the slot must be claimed in the database.
    enabled: bool,
    /// Runs missed before this slot.
    missed: Option<MonitorPoint>,
}

impl Due {
    pub(super) fn key(&self) -> (String, String) {
        (self.workspace.clone(), self.monitor.clone())
    }

    /// Claims the slot and records the runs missed before it. `false` means nothing to run: someone
    /// claimed the slot, or the monitor was just paused, rescheduled or deleted.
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

/// Checks one monitor at `at`. Returns the run due now.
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
    // A new schedule counts from now, with no catch-up over the past on it.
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
    // A slot waiting its turn is not claimed in the database yet but is no longer new work.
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
    // Without catch-up there is nothing to wait for, so claim at once.
    if skips && due.missed.is_some() {
        due.claim(app)?;
        return Ok(None);
    }
    lock(&app.clock().pending).insert(key, slots.last);
    Ok(Some(due))
}
