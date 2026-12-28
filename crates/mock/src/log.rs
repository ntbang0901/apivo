//! The call log: what the mock tells whoever runs it, always masked.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::examples::Candidate;

/// Each body in the log keeps at most this much.
pub const KEPT_BODY: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum CallKind {
    #[default]
    Call,
    /// Something the mock did by itself, such as answering the browser's CORS question.
    System,
    /// The mock's code printed, ran a test or failed.
    Script,
    /// The code changed `pm.state`.
    State,
}

impl CallKind {
    /// The name stored in the log.
    pub fn name(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::System => "system",
            Self::Script => "script",
            Self::State => "state",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CallRecord {
    #[ts(type = "number")]
    pub seq: u64,
    /// Milliseconds since 1970.
    #[ts(type = "number")]
    pub at: u64,
    pub kind: CallKind,
    pub method: String,
    /// Includes the part after `?`.
    pub path: String,
    /// 0 when there was no answer.
    pub status: u16,
    pub elapsed_ms: u32,
    pub example: Option<ExampleRef>,
    pub scenario: String,
    /// The fault applied.
    pub fault: Option<String>,
    /// One sentence on why the result is what it is.
    pub note: Option<String>,
    pub score: Option<i32>,
    /// Left empty when calls arrive faster than they can be recorded.
    pub detail: Option<CallDetail>,
    /// The number of the call this `script` or `state` line belongs to.
    #[ts(type = "number | null")]
    pub call: Option<u64>,
}

/// Quick counts of the calls of one run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockCounts {
    pub total: u32,
    pub matched: u32,
    pub unmatched: u32,
    pub faulted: u32,
    /// Number of calls not recorded in time.
    pub dropped: u32,
    /// Number of calls of each request.
    pub requests: BTreeMap<String, u32>,
}

impl MockCounts {
    pub fn add(&mut self, call: &CallRecord) {
        if call.kind != CallKind::Call {
            return;
        }
        self.total += 1;
        match &call.example {
            Some(example) => {
                self.matched += 1;
                *self.requests.entry(example.request.clone()).or_default() += 1;
            }
            None if call.status == 404 => self.unmatched += 1,
            None => {}
        }
        self.faulted += u32::from(call.fault.is_some());
    }
}

/// The example used to answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExampleRef {
    pub request: String,
    pub example: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CallDetail {
    pub request: Message,
    pub response: Message,
    pub candidates: Vec<Candidate>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Message {
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// `body` is base64 because it is not text.
    pub base64: bool,
    /// Only the start is kept.
    pub cut: bool,
}

/// A call with its secrets intact. Only lives in the memory of the running mock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawCall {
    pub path: String,
    pub request: Message,
    pub response: Message,
}

/// Masks secrets before a call leaves the mock.
pub trait Mask: Send + Sync {
    /// One header or parameter.
    fn field(&self, name: &str, value: &str) -> String;
    fn url(&self, url: &str) -> String;
    fn body(&self, text: &str) -> String;
}

/// Where log lines go. Must not block, since it is called right on the answering path.
pub trait Watcher: Send + Sync {
    fn record(&self, call: CallRecord);

    /// Another program on this machine, with the right token, asks the mock to stop.
    fn stop_asked(&self) {}
}
