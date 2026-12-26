//! Kết quả của một lần chạy.

use std::time::Duration;

use s1post_core::Scopes;
use serde_json::Value;

/// Kết quả của một script.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub scopes: Scopes,
    /// Request sau khi script sửa. Giống đầu vào nếu script không sửa gì.
    pub request: Value,
    /// Theo thứ tự xong, giống Postman.
    pub tests: Vec<TestResult>,
    /// `None` khi script không gọi `setNextRequest`.
    pub next_request: Option<NextRequest>,
    pub skip_request: bool,
    pub visualizer: Option<Visualizer>,
    pub error: Option<ScriptError>,
    /// Tên các biến toàn cục mất theo khi script này làm môi trường phải dựng lại.
    pub lost_globals: Vec<String>,
    pub elapsed: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextRequest {
    /// `setNextRequest(null)`.
    Stop,
    /// Tên hoặc ID.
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
    /// Thứ tự gọi trong script, bắt đầu từ 0.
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
