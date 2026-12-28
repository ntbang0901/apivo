//! Reads a run's result into a monitor point.

use std::sync::Arc;

use s1post_runner::LOGIN_NEEDED;
use tokio::sync::oneshot;

use super::{
    OfMonitor,
    after::after,
    conditions::{self, Since},
    locks,
    points::{self, MOST_ITEMS, MonitorPoint, PointItem, PointOutcome},
};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::run::{
        self,
        result::{RowOutcome, RunEntry, RunItemInfo, RunState},
        tally::RunSummary,
    },
};

/// What to remember from the start of a run to read its result correctly.
pub(super) struct Watch {
    pub(super) note: String,
    pub(super) slot: Option<i64>,
    pub(super) since: Since,
}

impl Watch {
    /// A scheduled run failing because of the machine rather than the server is not a server
    /// failure.
    fn excuse(&self, app: &App, point: &mut MonitorPoint) {
        if self.slot.is_none() || point.outcome != PointOutcome::Error {
            return;
        }
        if conditions::has_slept(app, &self.since) {
            point.outcome = PointOutcome::Slept;
            point.note = "the machine slept during the run".into();
        } else if point.items.iter().all(|item| item.1.is_none()) && !conditions::has_route(app) {
            point.outcome = PointOutcome::Offline;
            point.note = "the machine was offline".into();
        }
    }
}

pub(super) async fn finish(
    ctx: Ctx,
    of: Arc<OfMonitor>,
    finished: oneshot::Receiver<RunEntry>,
    started: RunEntry,
    watch: Watch,
    held: locks::Held,
) -> Result<MonitorPoint, ApiError> {
    let ended = finished.await.ok();
    let point = ctx
        .blocking(move |ctx| {
            let space = &ctx.space()?.id;
            let mut point = match ended {
                Some(entry) => point_of(ctx, &of, &entry)?,
                None => MonitorPoint {
                    run: Some(started.id),
                    at: started.at,
                    trigger: started.trigger.unwrap_or_default(),
                    outcome: PointOutcome::Error,
                    note: "the run result could not be saved".into(),
                    ..MonitorPoint::default()
                },
            };
            point.slot = watch.slot;
            watch.excuse(&ctx.app, &mut point);
            if !watch.note.is_empty() {
                point.note = match point.note.as_str() {
                    "" => watch.note,
                    problem => format!("{} · {problem}", watch.note),
                };
            }
            after(&ctx.app, space, &of.id, point)
        })
        .await;
    drop(held);
    point
}

fn point_of(ctx: &Ctx, of: &OfMonitor, entry: &RunEntry) -> Result<MonitorPoint, ApiError> {
    let detail = run::detail(ctx, entry.id)?;
    let items: Vec<RunItemInfo> = serde_json::from_value(detail.items)?;
    let summary: RunSummary = match detail.summary {
        Some(summary) => serde_json::from_value(summary)?,
        None => RunSummary::default(),
    };
    let mut steps: Vec<Step> = vec![];
    let mut first_problem = None;
    let mut login = None;
    let mut script_error = false;
    run::each_row(ctx, entry.id, |row| {
        if row.outcome == RowOutcome::Skipped {
            return;
        }
        let info = items.get(row.item as usize);
        let name = info.map(|info| info.name.clone()).unwrap_or_default();
        let outcome = match row.outcome {
            RowOutcome::Error => PointOutcome::Error,
            RowOutcome::Failed => PointOutcome::Failed,
            RowOutcome::Passed | RowOutcome::Skipped => PointOutcome::Passed,
        };
        script_error |= row.outcome == RowOutcome::Failed && row.passed >= row.tests;
        if let Some(problem) = &row.problem {
            if problem.starts_with(LOGIN_NEEDED) && login.is_none() {
                login = Some(format!(
                    "{name}: {problem}. Open the app and send this request once to sign in again"
                ));
            }
            first_problem.get_or_insert_with(|| format!("{name}: {problem}"));
        }
        let id = info.and_then(|info| info.id.clone()).unwrap_or_default();
        Step::add(&mut steps, id, row.status, row.elapsed, outcome);
    })?;
    let requests = steps.iter().map(|step| step.count).sum();
    let bad = steps.iter().map(|step| step.bad).sum();
    let times: Vec<u32> = steps.iter().flat_map(|step| step.times.clone()).collect();
    let refused = of.refusals();
    let outcome = match entry.state {
        RunState::Stopped => PointOutcome::Stopped,
        _ if !refused.is_empty() || login.is_some() => PointOutcome::Blocked,
        RunState::TimedOut => PointOutcome::TimedOut,
        RunState::Interrupted => PointOutcome::Error,
        _ if entry.counts.errors > 0 || script_error => PointOutcome::Error,
        _ if entry.counts.failed > 0 || entry.counts.tests_failed > 0 => PointOutcome::Failed,
        _ => PointOutcome::Passed,
    };
    let note = match outcome {
        PointOutcome::Passed => summary.write_error.clone().unwrap_or_default(),
        PointOutcome::Stopped => "stopped midway".into(),
        PointOutcome::Blocked => refused.first().cloned().or(login).unwrap_or_default(),
        PointOutcome::TimedOut => "a run exceeded its time limit".into(),
        _ => first_problem.or(summary.stopped_by).unwrap_or_default(),
    };
    Ok(MonitorPoint {
        id: 0,
        run: Some(entry.id),
        at: entry.at,
        slot: None,
        trigger: entry.trigger.unwrap_or_default(),
        outcome,
        note,
        elapsed: millis(entry.elapsed),
        requests,
        bad,
        tests: entry.counts.tests,
        tests_failed: entry.counts.tests_failed,
        average: points::average(&times),
        items: steps.into_iter().take(MOST_ITEMS).map(Step::item).collect(),
    })
}

fn millis(value: f64) -> u32 {
    // Enough for over 49 days, and `as` already clamps both ends.
    value.round() as u32
}

/// One request across all iterations of a run.
struct Step {
    id: String,
    status: Option<u16>,
    times: Vec<u32>,
    count: u32,
    bad: u32,
    worst: PointOutcome,
}

impl Step {
    fn add(
        steps: &mut Vec<Step>,
        id: String,
        status: Option<u16>,
        elapsed: f64,
        outcome: PointOutcome,
    ) {
        let at = steps.iter().position(|step| step.id == id);
        let step = match at {
            Some(at) => &mut steps[at],
            None => {
                steps.push(Step {
                    id,
                    status: None,
                    times: vec![],
                    count: 0,
                    bad: 0,
                    worst: PointOutcome::Passed,
                });
                let last = steps.len() - 1;
                &mut steps[last]
            }
        };
        step.count += 1;
        step.bad += u32::from(outcome.is_failure());
        if status.is_some() {
            step.status = status;
            step.times.push(millis(elapsed));
        }
        // Không gửi được nói nhiều hơn test hỏng.
        if outcome == PointOutcome::Error || step.worst == PointOutcome::Passed {
            step.worst = outcome;
        }
    }

    fn item(self) -> PointItem {
        let average = points::average(&self.times).unwrap_or_default();
        PointItem(self.id, self.status, average, self.worst)
    }
}
