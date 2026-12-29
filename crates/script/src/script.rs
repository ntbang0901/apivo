//! A script and what it sees.

use std::{sync::Arc, time::Duration};

use apivo_core::{Headers, Scopes};
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Veil;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    PreRequest,
    Test,
    /// A mock's code: runs forever, receiving requests one by one through [`crate::Host::mock_wait`]. [`Context::request`]
    /// is then the mock's settings, such as `{ "port": 4500 }`.
    Mock,
}

#[derive(Clone, Debug)]
pub struct Script {
    pub phase: Phase,
    pub source: String,
    /// The name shown in stack traces, so the user knows which script failed.
    pub name: String,
    pub context: Context,
    pub timeout: Option<Duration>,
}

/// What a script sees.
#[derive(Clone, Debug)]
pub struct Context {
    pub request_id: String,
    pub request_name: String,
    /// Starting at 0.
    pub iteration: u32,
    pub iteration_count: u32,
    /// The names of each level from the collection down to the request, for `pm.execution.location`.
    pub location: Vec<String>,
    /// The name of the collection, folder or request holding this script, for `pm.execution.location.current`.
    pub owner: String,
    pub scopes: Scopes,
    /// The request as v2.1 JSON, with `{{variables}}` intact when run before sending.
    pub request: Value,
    pub response: Option<ResponseView>,
    /// The cookies of the URL just sent.
    pub cookies: Vec<CookieView>,
    /// Covers secret values in `scopes`. The request, response and cookies above are covered by
    /// whoever builds this.
    pub veil: Option<Arc<dyn Veil>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResponseView {
    pub status: u16,
    pub reason: String,
    pub headers: Headers,
    pub body: Bytes,
    pub time_ms: u64,
    /// Number of body bytes on the wire.
    pub size: u64,
}

/// Time in seconds since 1970.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CookieView {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub host_only: bool,
    pub path: String,
    pub expires: Option<i64>,
    pub max_age: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
}
