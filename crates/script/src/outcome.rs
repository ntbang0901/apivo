//! The outcome of one run.

use std::time::Duration;

use s1post_core::Scopes;
use serde_json::Value;

/// The result of one script.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub scopes: Scopes,
    /// The request after the script changed it. Same as the input when the script changed nothing.
    pub request: Value,
    /// In order of completion.
    pub tests: Vec<TestResult>,
    /// `None` when the script did not call `setNextRequest`.
    pub next_request: Option<NextRequest>,
    pub skip_request: bool,
    pub visualizer: Option<Visualizer>,
    pub error: Option<ScriptError>,
    /// Names of the globals lost because this script forced the environment to be rebuilt.
    pub lost_globals: Vec<String>,
    pub elapsed: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextRequest {
    /// `setNextRequest(null)`.
    Stop,
    /// Name or ID.
    Go(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Visualizer {
    pub template: String,
    pub data: Value,
    pub options: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestResult {
    pub name: String,
    /// The call order in the script, starting at 0.
    pub index: u32,
    pub status: TestStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestStatus {
    Passed,
    Failed(ScriptError),
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{name}: {message}")]
pub struct ScriptError {
    /// `AssertionError`, `TypeError`, `TimeoutError`…
    pub name: String,
    pub message: String,
    pub stack: Option<String>,
}
