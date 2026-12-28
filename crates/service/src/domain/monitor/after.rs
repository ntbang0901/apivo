//! What happens after each run, whether it could run or not.

use super::points::{MonitorPoint, PointOutcome};
use crate::{ApiError, App, AppEvent, domain::trash::DAY};

/// Most runs kept per monitor even within retention: a per-minute schedule makes over 100,000 runs
/// in a few months.
const MOST_POINTS: u32 = 50_000;

/// Records the run, recomputes status, prunes and tells every window. Returns the run with its ID.
pub(super) fn after(
    app: &App,
    space: &str,
    monitor: &str,
    mut point: MonitorPoint,
) -> Result<MonitorPoint, ApiError> {
    let db = app.db();
    point.id = db.add_point(space, monitor, &point.record()?)?;
    let row = db.monitor_row(space, monitor)?;
    let mut failures = row.as_ref().map_or(0, |row| row.failures);
    match point.outcome {
        outcome if outcome.is_failure() => {
            failures = failures.saturating_add(1);
            db.set_health(space, monitor, failures, "unhealthy")?;
        }
        PointOutcome::Passed => db.set_health(space, monitor, 0, "healthy")?,
        _ => {}
    }
    let keep = app.settings().monitors.clone();
    let oldest = point.at - i64::from(keep.keep_days.max(1)) * DAY;
    db.prune_points(space, monitor, oldest, MOST_POINTS)?;
    let bad = [
        PointOutcome::Failed,
        PointOutcome::Error,
        PointOutcome::TimedOut,
        PointOutcome::Blocked,
    ]
    .map(PointOutcome::name);
    db.trim_monitor_runs(space, monitor, keep.keep_runs.max(1), keep.keep_bad, &bad)?;
    let event = AppEvent::MonitorRan {
        monitor: monitor.to_owned(),
        point: point.clone(),
    };
    app.emit(Some(space.to_owned()), event);
    Ok(point)
}
