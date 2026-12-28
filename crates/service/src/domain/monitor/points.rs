//! Results of each run, and statistics computed from them.

use s1post_local::{NewPoint, PointFilter, PointRow};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, domain::run::result::RunTrigger};

/// Beyond this many requests a run records details only of the first ones.
pub(super) const MOST_ITEMS: usize = 500;

/// How a monitor run ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PointOutcome {
    #[default]
    Passed,
    /// A test failed.
    Failed,
    /// Could not send, or a script error.
    Error,
    TimedOut,
    /// Could not run: the monitor needs something and there is nobody to ask.
    Blocked,
    /// The user stopped it, or the app quit midway.
    Stopped,
    /// The scheduled run did not happen: machine off or asleep, app closed, or the previous run
    /// unfinished.
    Missed,
    /// The machine was offline.
    Offline,
    /// The machine slept during the run.
    Slept,
}

impl PointOutcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Error => "error",
            Self::TimedOut => "timedOut",
            Self::Blocked => "blocked",
            Self::Stopped => "stopped",
            Self::Missed => "missed",
            Self::Offline => "offline",
            Self::Slept => "slept",
        }
    }

    fn read(name: &str) -> Self {
        serde_json::from_value(name.into()).unwrap_or(Self::Error)
    }

    /// The monitor is failing, unlike a run that says nothing about it.
    pub fn is_failure(self) -> bool {
        matches!(
            self,
            Self::Failed | Self::Error | Self::TimedOut | Self::Blocked
        )
    }
}

/// Request ID, status, milliseconds, outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PointItem(pub String, pub Option<u16>, pub u32, pub PointOutcome);

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MonitorPoint {
    pub id: i64,
    /// The run whose details can be viewed. `null` when this one sent nothing.
    pub run: Option<i64>,
    pub at: i64,
    /// The scheduled time this run serves.
    pub slot: Option<i64>,
    pub trigger: RunTrigger,
    pub outcome: PointOutcome,
    /// The main thing that happened, empty when everything passed.
    pub note: String,
    /// Milliseconds.
    pub elapsed: u32,
    pub requests: u32,
    /// Failed requests.
    pub bad: u32,
    pub tests: u32,
    pub tests_failed: u32,
    /// Average milliseconds waiting on the server.
    pub average: Option<u32>,
    pub items: Vec<PointItem>,
}

impl MonitorPoint {
    pub fn read(row: PointRow) -> Self {
        let point = row.point;
        Self {
            id: row.id,
            run: point.run,
            at: point.at,
            slot: point.slot,
            trigger: serde_json::from_value(point.trigger.into()).unwrap_or_default(),
            outcome: PointOutcome::read(&point.outcome),
            note: point.note,
            elapsed: point.elapsed,
            requests: point.requests,
            bad: point.bad,
            tests: point.tests,
            tests_failed: point.tests_failed,
            average: point.average,
            items: serde_json::from_str(&point.items).unwrap_or_default(),
        }
    }

    pub(super) fn record(&self) -> Result<NewPoint, ApiError> {
        Ok(NewPoint {
            run: self.run,
            at: self.at,
            slot: self.slot,
            trigger: self.trigger.name().into(),
            outcome: self.outcome.name().into(),
            note: self.note.clone(),
            elapsed: self.elapsed,
            requests: self.requests,
            bad: self.bad,
            tests: self.tests,
            tests_failed: self.tests_failed,
            average: self.average,
            items: serde_json::to_string(&self.items)?,
        })
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct ReadPoints {
    id: String,
    /// Milliseconds, this moment included.
    from: Option<i64>,
    /// Milliseconds, this moment excluded.
    to: Option<i64>,
    /// Only runs older than the one with this ID.
    before: Option<i64>,
    limit: Option<u32>,
    outcomes: Option<Vec<PointOutcome>>,
    triggers: Option<Vec<RunTrigger>>,
    /// Only runs that had this request.
    request: Option<String>,
}

/// Newest first.
pub(super) async fn points(ctx: Ctx, params: ReadPoints) -> Result<Vec<MonitorPoint>, ApiError> {
    ctx.blocking(move |ctx| {
        let outcomes = params.outcomes.unwrap_or_default();
        let triggers = params.triggers.unwrap_or_default();
        let filter = PointFilter {
            from: params.from,
            to: params.to,
            before: params.before,
            // Filtering by request has to read each run to know whether it counts.
            limit: params.limit.filter(|_| params.request.is_none()),
            outcomes: outcomes.iter().map(|one| one.name().into()).collect(),
            triggers: triggers.iter().map(|one| one.name().into()).collect(),
        };
        let rows = ctx.db().points(&ctx.space()?.id, &params.id, &filter)?;
        let mut found: Vec<MonitorPoint> = rows.into_iter().map(MonitorPoint::read).collect();
        if let Some(request) = &params.request {
            found.retain(|point| point.items.iter().any(|item| item.0 == *request));
            found.truncate(params.limit.map_or(usize::MAX, |limit| limit as usize));
        }
        Ok(found)
    })
    .await
}

pub(super) fn average(times: &[u32]) -> Option<u32> {
    let count = u64::try_from(times.len()).ok().filter(|&count| count > 0)?;
    let total: u64 = times.iter().map(|&time| u64::from(time)).sum();
    u32::try_from(total / count).ok()
}
