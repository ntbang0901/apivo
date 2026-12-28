//! The boundary between a script and the rest of the program.

use std::fmt;

use async_trait::async_trait;
use bytes::Bytes;
use s1post_core::{Scopes, Variable};
use serde_json::{Map, Value};

use crate::{CookieView, ResponseView, TestResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Log,
    Info,
    Warn,
    Error,
    Debug,
}

/// What a script asks the outside to do.
#[async_trait]
pub trait Host: Send + Sync {
    /// Called as soon as the script prints, in order.
    fn console(&self, level: LogLevel, values: Vec<Value>);

    /// `console.clear()`. A caller that cannot clear ignores it.
    fn console_clear(&self) {}

    /// The value of a `{{name}}` that no variable has, for `pm.variables.replaceIn`.
    fn named(&self, _name: &str) -> Option<String> {
        None
    }

    /// Called as soon as the script sets a variable, before anything it prints afterwards.
    fn variable_set(&self, _variable: Variable) {}

    /// Called as soon as a test has a result.
    fn test(&self, _result: &TestResult) {}

    /// `pm.sendRequest`. `request` is v2.1 JSON.
    async fn send_request(&self, request: Value) -> Result<SendReply, HostError>;

    /// `pm.execution.runRequest`.
    async fn run_request(&self, call: RunCall) -> RunReply;

    async fn cookies(&self, call: CookieCall) -> Result<Vec<CookieView>, HostError>;

    /// Returns the secret value for `Get`, `None` for the other two commands or when there is no secret.
    async fn vault(&self, call: VaultCall) -> Result<Option<String>, HostError>;

    /// `pm.datasets`. Returns JSON that the script receives as is.
    async fn dataset(&self, _call: DatasetCall) -> Result<Value, HostError> {
        Err(HostError {
            message: "there are no datasets here for pm.datasets".into(),
            ..HostError::default()
        })
    }

    /// [`crate::Phase::Mock`] waits for the next request: its description and body.
    async fn mock_wait(&self) -> Result<(Value, Option<Bytes>), HostError> {
        Err(not_a_mock())
    }

    /// What mock code does right away, such as sending the response or reading state. `bytes` is the accompanying
    /// non-text data.
    fn mock(&self, _operation: Value, _bytes: Option<Bytes>) -> Result<Value, HostError> {
        Err(not_a_mock())
    }
}

fn not_a_mock() -> HostError {
    HostError {
        message: "only mock code can use this".into(),
        ..HostError::default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DatasetCall {
    Open(Box<DatasetQuery>),
    /// The next rows of an opened result.
    Next {
        cursor: u32,
    },
    Close {
        cursor: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DatasetQuery {
    /// The ID or name of a dataset.
    pub dataset: String,
    pub what: DatasetAsked,
    /// The values for the `?`.
    pub params: Vec<Value>,
    /// Variables at call time, for `{{name}}` in a saved view.
    pub scopes: Scopes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatasetAsked {
    /// The ID or name of a view or source.
    View(String),
    /// SQL written by the script, without variable substitution. `source` queries the database of that source directly.
    Sql { sql: String, source: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SendReply {
    pub response: ResponseView,
    pub cookies: Vec<CookieView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunCall {
    pub name_or_id: String,
    /// Variables for this call only, winning over all others.
    pub variables: Map<String, Value>,
    /// Variables at call time, including what the script just set.
    pub scopes: Scopes,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunReply {
    /// `None` when that request skipped itself.
    pub reply: Result<Option<SendReply>, HostError>,
    /// Variables after that request ran. The calling script sees changes to the environment, collection and globals.
    /// Local variables of the child request do not spread out.
    pub scopes: Scopes,
}

/// The commands of `pm.cookies.jar()`. Read and write commands return the cookies concerned, delete commands return nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum CookieCall {
    Get { url: String, name: String },
    All { url: String },
    Set { url: String, cookie: CookieView },
    Unset { url: String, name: String },
    Clear { url: String },
}

#[derive(Clone, PartialEq, Eq)]
pub enum VaultCall {
    Get { key: String },
    Set { key: String, value: String },
    Unset { key: String },
}

/// Written by hand so secret values do not slip into logs.
impl fmt::Debug for VaultCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (command, key) = match self {
            Self::Get { key } => ("Get", key),
            Self::Set { key, .. } => ("Set", key),
            Self::Unset { key } => ("Unset", key),
        };
        f.debug_struct(command)
            .field("key", key)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct HostError {
    /// A Node-style code such as `ECONNREFUSED`, set as `error.code` in the script.
    pub code: Option<String>,
    pub message: String,
    /// The other fields of a Node-style error, such as `syscall` and `hostname`.
    pub fields: Map<String, Value>,
}
