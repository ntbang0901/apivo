//! JSON passed between Rust and JavaScript.

use apivo_core::Headers;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

pub(crate) use crate::changes::ChangedScopes;
use crate::{
    CookieCall, CookieView, HostError, NextRequest, Phase, ResponseView, Script, ScriptError,
    VaultCall, Visualizer,
};

/// Reads JSON produced by `JSON.stringify`. A JavaScript string may hold half a UTF-16 character, which Rust cannot
/// hold, so that half becomes U+FFFD instead of losing the whole value.
pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(text).or_else(|_| serde_json::from_str(&replace_lone_surrogates(text)))
}

/// `JSON.stringify` only writes `\ud8xx` for lone halves; full pairs are written directly.
fn replace_lone_surrogates(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        let escape = &rest[at..];
        let is_surrogate = escape.len() >= 6
            && escape[1..].starts_with("ud")
            && matches!(escape.as_bytes()[3], b'8' | b'9' | b'a'..=b'f');
        let length = if is_surrogate { 6 } else { 2 };
        out.push_str(&rest[..at]);
        out.push_str(if is_surrogate {
            "\\ufffd"
        } else {
            &escape[..length]
        });
        rest = &escape[length..];
    }
    out.push_str(rest);
    out
}

/// The script's file name in stack traces. The user also sees it when printing `error.stack`.
pub(crate) fn file_name(script: &Script) -> String {
    // Each stack frame is one line.
    let name = script.name.replace(|c: char| c.is_control(), " ");
    if name.trim().is_empty() {
        "script".into()
    } else {
        name
    }
}

/// On the same line as the script's first line, so line numbers in `error.stack` match what the user wrote.
///
/// `with` brings this script's own `pm`, `console` and timers into its sight. Functions a script leaves for later ones
/// therefore still use the old `pm`. The `;` turns a leading `'use strict'` line of the script into a plain string:
/// old scripts often have that line and still assign undeclared variables.
pub(crate) const WRAP_START: &str =
    "(function () { with (arguments[0]) return async function () {;";
pub(crate) const WRAP_END: &str = "\n}; })";
/// [`WRAP_END`] with one closing brace less.
pub(crate) const WRAP_END_SHORT: &str = "\n; })";

pub(crate) fn input(script: &Script, body: u32) -> String {
    let context = &script.context;
    let covered = context
        .veil
        .as_deref()
        .map(|veil| crate::veil::covered(veil, &context.scopes));
    json!({
        "info": {
            "eventName": match script.phase {
                Phase::PreRequest => "prerequest",
                Phase::Test => "test",
                Phase::Mock => "mock",
            },
            "iteration": context.iteration,
            "iterationCount": context.iteration_count,
            "requestName": context.request_name,
            "requestId": context.request_id,
        },
        "location": context.location,
        "owner": context.owner,
        "scopes": covered.as_ref().unwrap_or(&context.scopes),
        "request": context.request,
        "response": context.response.as_ref().map(|view| response(view, body)),
        "cookies": context.cookies,
        "script": {
            "source": script.source,
            "file": file_name(script),
            "columnsBefore": WRAP_START.len(),
        },
    })
    .to_string()
}

/// `body` is where Rust keeps the bytes, so they are not copied into JavaScript when the script never reads them.
fn response(view: &ResponseView, body: u32) -> Value {
    json!({
        "status": view.status,
        "reason": view.reason,
        "headers": headers(&view.headers),
        "timeMs": view.time_ms,
        "size": view.size,
        "body": body,
        "bodySize": view.body.len(),
    })
}

fn headers(headers: &Headers) -> Vec<Value> {
    headers
        .iter()
        .map(|header| json!({ "key": header.name, "value": header.value }))
        .collect()
}

pub(crate) fn reply(view: &ResponseView, cookies: &[CookieView], body: u32) -> Value {
    json!({ "response": response(view, body), "cookies": cookies })
}

pub(crate) fn host_error(error: &HostError) -> Value {
    json!({ "message": error.message, "code": error.code, "fields": error.fields })
}

#[derive(Deserialize)]
pub(crate) struct RunPayload {
    pub request: String,
    #[serde(default)]
    pub variables: Map<String, Value>,
    #[serde(default)]
    pub scopes: ChangedScopes,
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "camelCase")]
pub(crate) enum DatasetPayload {
    Open(Box<OpenPayload>),
    Next { cursor: u32 },
    Close { cursor: u32 },
}

#[derive(Deserialize)]
pub(crate) struct OpenPayload {
    pub dataset: String,
    pub view: Option<String>,
    #[serde(default)]
    pub sql: String,
    pub source: Option<String>,
    #[serde(default)]
    pub params: Vec<Value>,
    #[serde(default)]
    pub scopes: ChangedScopes,
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "camelCase")]
pub(crate) enum CookiePayload {
    Get { url: String, name: String },
    GetAll { url: String },
    Set { url: String, cookie: CookieView },
    Unset { url: String, name: String },
    Clear { url: String },
}

impl From<CookiePayload> for CookieCall {
    fn from(payload: CookiePayload) -> Self {
        match payload {
            CookiePayload::Get { url, name } => Self::Get { url, name },
            CookiePayload::GetAll { url } => Self::All { url },
            CookiePayload::Set { url, cookie } => Self::Set { url, cookie },
            CookiePayload::Unset { url, name } => Self::Unset { url, name },
            CookiePayload::Clear { url } => Self::Clear { url },
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "camelCase")]
pub(crate) enum VaultPayload {
    Get { key: String },
    Set { key: String, value: String },
    Unset { key: String },
}

impl From<VaultPayload> for VaultCall {
    fn from(payload: VaultPayload) -> Self {
        match payload {
            VaultPayload::Get { key } => Self::Get { key },
            VaultPayload::Set { key, value } => Self::Set { key, value },
            VaultPayload::Unset { key } => Self::Unset { key },
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct ErrorPayload {
    name: String,
    message: String,
    stack: Option<String>,
}

impl From<ErrorPayload> for ScriptError {
    fn from(payload: ErrorPayload) -> Self {
        Self {
            name: payload.name,
            message: payload.message,
            stack: payload.stack,
        }
    }
}

/// What the script changed. What is not here stays as it was.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Finished {
    pub scopes: ChangedScopes,
    pub request: Option<Value>,
    next: Option<NextPayload>,
    visualizer: Option<VisualizerPayload>,
    error: Option<ErrorPayload>,
}

#[derive(Deserialize)]
struct NextPayload {
    to: Option<String>,
}

#[derive(Deserialize)]
struct VisualizerPayload {
    template: String,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    options: Value,
}

impl Finished {
    pub(crate) fn next_request(&mut self) -> Option<NextRequest> {
        let next = self.next.take()?;
        Some(next.to.map_or(NextRequest::Stop, NextRequest::Go))
    }

    pub(crate) fn visualizer(&mut self) -> Option<Visualizer> {
        let VisualizerPayload {
            template,
            data,
            options,
        } = self.visualizer.take()?;
        Some(Visualizer {
            template,
            data,
            options,
        })
    }

    pub(crate) fn error(&mut self) -> Option<ScriptError> {
        self.error.take().map(ScriptError::from)
    }
}
