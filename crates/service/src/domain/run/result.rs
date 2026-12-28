//! The result of one run, as the UI shows it.

use s1post_local::{INTERRUPTED, RUNNING, RunRecord};
use s1post_store::RunConfig;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::tally::RunSummary;
use crate::{
    ApiError,
    domain::{
        console::{Level, TrafficSource},
        request::report::{ScriptPhase, SendReport},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunState {
    #[default]
    Running,
    Completed,
    /// The user pressed stop.
    Stopped,
    /// Stopped at the first failure as configured.
    StoppedOnFailure,
    TimedOut,
    /// The app quit or failed before it finished.
    Interrupted,
}

impl RunState {
    /// How it is written in the database.
    pub fn name(self) -> &'static str {
        match self {
            Self::Running => RUNNING,
            Self::Completed => "completed",
            Self::Stopped => "stopped",
            Self::StoppedOnFailure => "stoppedOnFailure",
            Self::TimedOut => "timedOut",
            Self::Interrupted => INTERRUPTED,
        }
    }
}

/// Where this run came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunSource {
    #[default]
    App,
    /// `s1post run`'s JSON.
    Cli,
    Newman,
    Postman,
}

impl RunSource {
    pub fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Cli => "cli",
            Self::Newman => "newman",
            Self::Postman => "postman",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunCounts {
    /// Requests planned across all iterations. Scripts changing the path may make the done count
    /// differ.
    pub planned: u32,
    pub done: u32,
    pub passed: u32,
    pub failed: u32,
    /// No response received.
    pub errors: u32,
    pub skipped: u32,
    /// Requests with engine notes.
    pub warned: u32,
    pub tests: u32,
    pub tests_failed: u32,
}

impl RunCounts {
    pub fn add(&mut self, row: &RunRow) {
        self.done += 1;
        match row.outcome {
            RowOutcome::Passed => self.passed += 1,
            RowOutcome::Failed => self.failed += 1,
            RowOutcome::Error => self.errors += 1,
            RowOutcome::Skipped => self.skipped += 1,
        }
        self.warned += u32::from(row.warnings > 0);
        self.tests += row.tests;
        // An imported file may hold absurd numbers.
        self.tests_failed += row.tests.saturating_sub(row.passed);
    }
}

/// One run in the list.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunEntry {
    pub id: i64,
    pub at: i64,
    pub name: String,
    /// IDs of the collections, folders and requests chosen.
    pub targets: Vec<String>,
    pub environment: Option<String>,
    pub environment_name: String,
    pub source: RunSource,
    pub state: RunState,
    /// Milliseconds.
    pub elapsed: f64,
    pub counts: RunCounts,
    /// ID of the monitor that ran it, `null` when the user did.
    pub monitor: Option<String>,
    /// Why the monitor ran.
    pub trigger: Option<RunTrigger>,
}

/// Why a monitor ran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunTrigger {
    #[default]
    Schedule,
    /// The user pressed Run in the app.
    Manual,
    /// Called from the command line, for example in CI.
    Cli,
}

impl RunTrigger {
    pub fn name(self) -> &'static str {
        match self {
            Self::Schedule => "schedule",
            Self::Manual => "manual",
            Self::Cli => "cli",
        }
    }
}

impl RunEntry {
    pub fn read(record: RunRecord) -> Result<Self, ApiError> {
        let RunRecord {
            id,
            at,
            name,
            targets,
            environment,
            environment_name,
            source,
            state,
            elapsed,
            counts,
            monitor,
            trigger,
        } = record;
        Ok(Self {
            id,
            at,
            name,
            targets,
            environment,
            environment_name,
            source: serde_json::from_value(source.into())?,
            state: serde_json::from_value(state.into())?,
            elapsed,
            counts: serde_json::from_value(counts)?,
            monitor,
            trigger: trigger
                .map(|name| serde_json::from_value(name.into()))
                .transpose()?,
        })
    }
}

/// One request in the run's list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunItemInfo {
    /// `null` when the imported file does not say.
    pub id: Option<String>,
    pub name: String,
    pub method: String,
    /// Collection name, then folders from the outside in.
    pub path: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RowOutcome {
    #[default]
    Passed,
    /// A failed test or a script error.
    Failed,
    /// No response received.
    Error,
    Skipped,
}

/// A request finished in one iteration, enough to draw a row.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunRow {
    /// Completion order, from 0 without gaps.
    pub seq: u32,
    /// From 0.
    pub iteration: u32,
    /// Position in the run's request list.
    pub item: u32,
    pub outcome: RowOutcome,
    pub status: Option<u16>,
    /// Milliseconds waiting for the server, scripts excluded.
    pub elapsed: f64,
    pub size: u64,
    /// Passed tests. Skipped tests count neither here nor in `tests`.
    pub passed: u32,
    pub tests: u32,
    /// Above 1 when it had to be retried.
    pub attempt: u32,
    pub warnings: u32,
    /// The first failure reason.
    pub problem: Option<String>,
}

/// One place to run: which request, in which iteration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunPick {
    pub item: String,
    pub iteration: u32,
}

/// How a run was run, enough to repeat it exactly.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunSetup {
    pub config: RunConfig,
    /// Run only these. Empty runs everything.
    pub only: Vec<RunPick>,
    pub iterations: u32,
}

#[derive(Debug, Serialize, TS)]
pub struct OpenedRun {
    pub entry: RunEntry,
    pub setup: RunSetup,
    pub items: Vec<RunItemInfo>,
    /// `null` while running.
    pub summary: Option<RunSummary>,
}

/// A console line of a request in the run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunLine {
    Log {
        level: Level,
        values: Vec<Value>,
    },
    Warning {
        text: String,
    },
    /// One exchange on the network.
    Sent {
        source: TrafficSource,
        method: String,
        url: String,
        status: Option<u16>,
        elapsed: f64,
        error: Option<String>,
    },
    /// This attempt failed and was retried.
    Retried {
        attempt: u32,
        problem: String,
    },
    /// This many more lines, not kept.
    More {
        count: u32,
    },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Detail {
    pub report: SendReport,
    pub lines: Vec<RunLine>,
    /// The response had a body that was not kept.
    pub body_dropped: bool,
    pub lost_sends: Vec<LostSend>,
    /// The iteration's data row, masked.
    pub data: Vec<RunDatum>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
pub struct RunDatum {
    pub name: String,
    pub value: String,
}

/// A `pm.sendRequest` without an answer.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LostSend {
    pub phase: ScriptPhase,
    /// Method and URL.
    pub request: String,
    pub code: Option<String>,
    pub message: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunItemView {
    pub report: SendReport,
    pub lines: Vec<RunLine>,
    /// `false` when the response had a body that was not kept, by configuration or size.
    pub body_saved: bool,
    /// The iteration's data row, masked. Empty when the run had no data.
    pub data: Vec<RunDatum>,
}
