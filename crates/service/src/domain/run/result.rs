//! Kết quả một lần chạy, ở dạng giao diện hiện được.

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
    /// Người dùng bấm dừng.
    Stopped,
    /// Dừng ở chỗ hỏng đầu tiên vì được đặt như vậy.
    StoppedOnFailure,
    TimedOut,
    /// App tắt hoặc gặp lỗi khi chưa chạy xong.
    Interrupted,
}

impl RunState {
    /// Cách ghi trong cơ sở dữ liệu.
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

/// Lần chạy này từ đâu ra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunSource {
    #[default]
    App,
    /// Bản JSON của `s1post run`.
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
    /// Số request định chạy, tính cả các vòng. Script đổi đường đi thì số đã xong có thể khác.
    pub planned: u32,
    pub done: u32,
    pub passed: u32,
    pub failed: u32,
    /// Không nhận được response.
    pub errors: u32,
    pub skipped: u32,
    /// Số request có lời nhắc của engine.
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
        // File nhập vào có thể ghi số vô lý.
        self.tests_failed += row.tests.saturating_sub(row.passed);
    }
}

/// Một lần chạy trong danh sách.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunEntry {
    pub id: i64,
    pub at: i64,
    pub name: String,
    /// ID của collection, folder và request được chọn để chạy.
    pub targets: Vec<String>,
    pub environment: Option<String>,
    pub environment_name: String,
    pub source: RunSource,
    pub state: RunState,
    /// Mili giây.
    pub elapsed: f64,
    pub counts: RunCounts,
    /// ID monitor đã chạy lần này, `null` khi người dùng tự chạy.
    pub monitor: Option<String>,
    /// Vì sao monitor chạy.
    pub trigger: Option<RunTrigger>,
}

/// Vì sao một monitor chạy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunTrigger {
    #[default]
    Schedule,
    /// Người dùng bấm chạy trong app.
    Manual,
    /// Gọi từ dòng lệnh, chẳng hạn trong CI.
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

/// Một request trong danh sách của lần chạy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunItemInfo {
    /// `null` khi file nhập vào không cho biết.
    pub id: Option<String>,
    pub name: String,
    pub method: String,
    /// Tên collection, rồi tới các folder từ ngoài vào trong.
    pub path: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RowOutcome {
    #[default]
    Passed,
    /// Có test hỏng hoặc script lỗi.
    Failed,
    /// Không nhận được response.
    Error,
    Skipped,
}

/// Một request đã chạy xong trong một vòng, đủ để vẽ một dòng.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunRow {
    /// Thứ tự chạy xong, bắt đầu từ 0 và không bỏ số nào.
    pub seq: u32,
    /// Bắt đầu từ 0.
    pub iteration: u32,
    /// Vị trí trong danh sách request của lần chạy.
    pub item: u32,
    pub outcome: RowOutcome,
    pub status: Option<u16>,
    /// Mili giây chờ server, không tính script.
    pub elapsed: f64,
    pub size: u64,
    /// Số test đạt. Test bị bỏ qua không tính vào đây và cả vào `tests`.
    pub passed: u32,
    pub tests: u32,
    /// Lớn hơn 1 khi đã phải gửi lại.
    pub attempt: u32,
    pub warnings: u32,
    /// Lý do hỏng đầu tiên.
    pub problem: Option<String>,
}

/// Một chỗ cần chạy: request nào, ở vòng nào.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunPick {
    pub item: String,
    pub iteration: u32,
}

/// Cách một lần chạy đã được chạy, đủ để chạy lại y như cũ.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunSetup {
    pub config: RunConfig,
    /// Chỉ chạy những chỗ này. Trống là chạy hết.
    pub only: Vec<RunPick>,
    pub iterations: u32,
}

#[derive(Debug, Serialize, TS)]
pub struct OpenedRun {
    pub entry: RunEntry,
    pub setup: RunSetup,
    pub items: Vec<RunItemInfo>,
    /// `null` khi còn đang chạy.
    pub summary: Option<RunSummary>,
}

/// Một dòng console của một request trong lần chạy.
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
    /// Một lượt đi ra mạng.
    Sent {
        source: TrafficSource,
        method: String,
        url: String,
        status: Option<u16>,
        elapsed: f64,
        error: Option<String>,
    },
    /// Lần thử này hỏng nên đã gửi lại.
    Retried {
        attempt: u32,
        problem: String,
    },
    /// Còn chừng này dòng nữa nhưng không giữ lại.
    More {
        count: u32,
    },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Detail {
    pub report: SendReport,
    pub lines: Vec<RunLine>,
    /// Response có body nhưng không giữ lại.
    pub body_dropped: bool,
    pub lost_sends: Vec<LostSend>,
    /// Dòng dữ liệu của vòng, đã che.
    pub data: Vec<RunDatum>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
pub struct RunDatum {
    pub name: String,
    pub value: String,
}

/// `pm.sendRequest` không có câu trả lời.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LostSend {
    pub phase: ScriptPhase,
    /// Method và URL.
    pub request: String,
    pub code: Option<String>,
    pub message: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunItemView {
    pub report: SendReport,
    pub lines: Vec<RunLine>,
    /// `false` khi response có body mà không được giữ, do cách chạy hoặc do quá lớn.
    pub body_saved: bool,
    /// Dòng dữ liệu của vòng, đã che. Trống khi lần chạy không có dữ liệu.
    pub data: Vec<RunDatum>,
}
