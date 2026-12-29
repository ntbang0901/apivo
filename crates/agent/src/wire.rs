//! The private line between `apivo mcp` and the running app: one JSON message per line, one
//! connection per call. Closing the connection cancels the call.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const VERSION: u32 = 1;

/// A longer line is refused.
pub const LONGEST_LINE: usize = 8 * 1024 * 1024;

/// The first and only line a caller sends.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Call {
    /// The line protocol.
    pub apivo: u32,
    /// The program's version, which must be the app's.
    pub version: String,
    /// The workspace folder, or `None` for the one the app has open.
    pub workspace: Option<String>,
    /// Empty only announces the session: the connection stays open as long as the agent lives.
    pub tool: String,
    #[serde(default)]
    pub args: Map<String, Value>,
    pub by: Caller,
    /// One per agent connection.
    pub session: String,
}

/// Who says they are calling. Nothing here is verified.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caller {
    pub name: String,
    /// The program that started `apivo mcp`.
    pub program: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    Progress(String),
    Result(Outcome),
}

/// What a tool gives back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub text: String,
    pub is_error: bool,
}

impl Outcome {
    pub fn done(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
        }
    }

    pub fn failed(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
        }
    }
}
