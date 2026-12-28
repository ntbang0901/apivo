//! The result of one send, as the UI shows it. The full response body is not here: it stays in Rust
//! and the UI asks for parts through `response.*`.

use std::time::{Duration, UNIX_EPOCH};

use s1post_core::{Body, Connection, Exchange, Header, Headers, Hop, Response, Timings, TlsInfo};
use s1post_local::now;
use s1post_runner::{
    ItemOutcome, ItemReport, Redactor, ScriptFailure, TestReport, call::Answer, reason_phrase,
};
use s1post_script::{Phase, ScriptError, TestStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    certificate::{CertificateView, chain, own},
    failure::{Barred, BarredView, Failure, FailureKind},
    owner::{self, Owners},
    stream::CutView,
};
use crate::domain::{keystore::StaleSecret, response::kind::ContentKind, vault};

/// Head of the body copied with each exchange, enough to read in the console.
pub(crate) const PREVIEW: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SendState {
    #[default]
    Answered,
    /// No response received, see `error`.
    Failed,
    /// The request is invalid and nothing was sent, see `error`.
    NotSent,
    /// A script called `pm.execution.skipRequest()`.
    Skipped,
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SendReport {
    /// Name of the response in memory, to read the body.
    pub id: String,
    /// History entry of this send. `null` when history is off.
    pub history: Option<i64>,
    pub at: i64,
    pub state: SendState,
    pub error: Option<Failure>,
    pub response: Option<ResponseView>,
    /// The part specific to a gRPC call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grpc: Option<s1post_grpc_call::Outcome>,
    /// Every exchange, redirects and sign-in probes included.
    pub hops: Vec<HopView>,
    pub tests: Vec<TestView>,
    pub script_errors: Vec<ScriptProblem>,
    pub warnings: Vec<String>,
    /// Variables in the request declared nowhere.
    pub missing_variables: Vec<String>,
    pub visualizer: Option<VisualizerView>,
    /// Times vault values were held back, script requests included.
    pub barred: Vec<BarredView>,
    /// A script could not read a vault item because the vault was locked. The request may still
    /// have been sent.
    pub locked_script: bool,
    /// A stale external store value the server rejected, dropped to fetch again next time.
    pub stale: Vec<StaleSecret>,
    /// Milliseconds from send to fully received, scripts excluded.
    pub elapsed: f64,
    /// Arrival time of each SSE event, so it survives reopening from history.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(skip)]
    pub arrivals: Vec<u32>,
    /// Environment selected at send, recorded only in history.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(skip)]
    pub environment: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct Pair {
    pub name: String,
    pub value: String,
    /// The UI masks this until the user reveals it.
    pub secret: bool,
}

impl Pair {
    /// Headers the app sent.
    pub fn sent(headers: &Headers, redactor: &Redactor) -> Vec<Self> {
        Self::list(headers, |header| {
            redactor.field(&header.name, &header.value) != header.value
        })
    }

    /// Headers the server returned. `Set-Cookie` is not treated as secret, since users open the
    /// response to see it. Redirect addresses are: OAuth returns tokens in them.
    pub(super) fn received(headers: &Headers, redactor: &Redactor) -> Vec<Self> {
        Self::list(headers, |header| {
            let shown = match header.name.to_ascii_lowercase().as_str() {
                "set-cookie" => return false,
                "location" | "content-location" => redactor.url(&header.value),
                _ => redactor.text(&header.value).into_owned(),
            };
            shown != header.value
        })
    }

    /// Removes vault values entirely. So do the same-named functions below.
    pub fn without(mut self, vaulted: &Redactor) -> Self {
        self.value = vaulted.known(&self.value).into_owned();
        self
    }

    fn list(headers: &Headers, is_secret: impl Fn(&Header) -> bool) -> Vec<Self> {
        let pair = |header: &Header| Self {
            name: header.name.clone(),
            value: header.value.clone(),
            secret: is_secret(header),
        };
        headers.iter().map(pair).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ResponseView {
    pub status: u16,
    pub reason: String,
    pub version: String,
    pub headers: Vec<Pair>,
    pub trailers: Vec<Pair>,
    /// Content type, lowercased without parameters.
    pub mime: String,
    pub language: ContentKind,
    /// Body bytes after decompression.
    pub size: u64,
    /// Bytes that crossed the network.
    pub header_bytes: u64,
    pub body_bytes: u64,
    /// Why decompression failed. The body is then raw bytes.
    pub decode_error: Option<String>,
    /// Set when the body is incomplete.
    pub cut: Option<CutView>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HopView {
    pub method: String,
    pub url: String,
    /// `url` after masking. `null` when the URL had nothing to mask.
    pub masked_url: Option<String>,
    pub version: String,
    pub headers: Vec<Pair>,
    pub header_bytes: u64,
    /// Body bytes that crossed the network.
    pub body_bytes: u64,
    pub body: BodyPreview,
    /// `null` when the failure came before a response.
    pub response: Option<HopResponse>,
    pub timings: TimingsView,
    pub connection: Option<ConnectionView>,
    pub refused_cookies: Vec<RefusedCookieView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HopResponse {
    pub status: u16,
    pub reason: String,
    pub version: String,
    pub headers: Vec<Pair>,
    pub header_bytes: u64,
    pub body_bytes: u64,
    pub body: BodyPreview,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct BodyPreview {
    /// `null` when the content is not text.
    pub text: Option<String>,
    /// `text` after masking. `null` when there was nothing to mask.
    pub masked: Option<String>,
    pub bytes: u64,
    /// `text` is only the head.
    pub truncated: bool,
}

/// Milliseconds per phase. `null` when a phase did not happen, such as on a reused connection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct TimingsView {
    pub started_at: i64,
    pub dns: Option<f64>,
    pub tcp: Option<f64>,
    pub tls: Option<f64>,
    pub send: f64,
    pub wait: f64,
    pub download: f64,
    pub total: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ConnectionView {
    pub local: Option<String>,
    pub remote: Option<String>,
    pub reused: bool,
    pub proxy: Option<String>,
    pub tls: Option<TlsView>,
    /// Name of the mock that answered instead of the host in the URL.
    pub mock: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct TlsView {
    pub version: String,
    pub cipher: String,
    pub alpn: Option<String>,
    pub verify_error: Option<String>,
    /// The server's certificate comes first.
    pub certificates: Vec<CertificateView>,
    /// Set when the server asked for a client certificate.
    pub client: Option<ClientAuthView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClientAuthView {
    /// The certificate sent. `null` when none matched the address.
    pub certificate: Option<CertificateView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RefusedCookieView {
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TestState {
    #[default]
    Passed,
    Failed,
    Skipped,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct TestView {
    pub name: String,
    pub state: TestState,
    pub message: Option<String>,
    pub phase: ScriptPhase,
    /// Name of the collection, folder or request holding the script.
    pub owner: String,
    /// `null` when the place is unclear, for example two share a name.
    pub owner_id: Option<String>,
    /// The line that failed the test, from 1.
    pub line: Option<u32>,
    /// Generated by a Tests table row, not written by the user.
    #[serde(default)]
    pub check: bool,
    /// `CheckLine.key` of that row.
    #[serde(default)]
    pub row: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScriptPhase {
    #[default]
    BeforeRequest,
    AfterResponse,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ScriptProblem {
    pub phase: ScriptPhase,
    pub owner: String,
    pub owner_id: Option<String>,
    pub line: Option<u32>,
    pub name: String,
    pub message: String,
    pub stack: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct VisualizerView {
    pub template: String,
    pub data: Value,
    pub options: Value,
}

/// The request that would be sent, before scripts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct PreviewView {
    pub method: String,
    pub url: String,
    pub headers: Vec<PreviewHeader>,
    /// Headers the app adds unless the user typed a same-named row.
    pub shadowed: Vec<PreviewHeader>,
    pub body: BodyPreview,
    pub warnings: Vec<String>,
    /// Why this request cannot be sent yet.
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct PreviewHeader {
    pub name: String,
    pub value: String,
    pub secret: bool,
    /// Added by the app, not typed.
    pub auto: bool,
    /// Replaces the same-named row the user typed.
    pub replaces: bool,
}

impl PreviewHeader {
    pub fn new(pair: Pair, auto: bool) -> Self {
        let Pair {
            name,
            value,
            secret,
        } = pair;
        Self {
            name,
            value,
            secret,
            auto,
            replaces: false,
        }
    }
}

impl SendReport {
    pub fn of(
        id: String,
        at: i64,
        item: &ItemReport,
        hops: Vec<HopView>,
        owners: &Owners,
        redactor: &Redactor,
    ) -> Self {
        let problem = |failure: &ScriptFailure| ScriptProblem::of(failure, owners, redactor);
        let hidden = |text: &String| redactor.text(text).into_owned();
        let mut report = Self {
            id,
            at,
            hops,
            tests: TestView::list(&item.tests, owners, redactor),
            script_errors: item.script_errors.iter().map(problem).collect(),
            missing_variables: missing_variables(&item.warnings),
            warnings: item.warnings.iter().map(hidden).collect(),
            visualizer: item.visualizer.as_ref().map(|view| VisualizerView {
                template: view.template.clone(),
                data: view.data.clone(),
                options: view.options.clone(),
            }),
            ..Self::default()
        };
        let failures = report.script_errors.iter().map(|one| &one.message);
        let broken = report.tests.iter().filter_map(|test| test.message.as_ref());
        report.locked_script = failures
            .chain(broken)
            .any(|text| text.contains(vault::LOCKED));
        match &item.outcome {
            ItemOutcome::Answered(exchange) => {
                report.elapsed = millis(exchange.total_time());
                report.response = Some(ResponseView::of(exchange, redactor));
            }
            ItemOutcome::Failed(error) => {
                let failure = Failure::of(error, redactor);
                // Held back before leaving the machine, unlike blocking on a server redirect.
                let is_held = failure.barred.as_ref().is_some_and(|at| !at.redirected);
                report.state = if is_held {
                    SendState::NotSent
                } else {
                    SendState::Failed
                };
                report.elapsed = error.hops.iter().map(|hop| millis(hop.timings.total)).sum();
                report.error = Some(failure);
            }
            ItemOutcome::NotSent(reason) => {
                report.state = SendState::NotSent;
                report.error = Some(Failure::not_sent(&redactor.text(reason)));
            }
            ItemOutcome::Called(answer) => report.elapsed = millis(answer.total),
            ItemOutcome::Skipped | ItemOutcome::Preview { .. } => report.state = SendState::Skipped,
        }
        report
    }

    /// Records what the vault held back. When no token could be fetched for that reason, the error
    /// must say so.
    pub fn bar(&mut self, barred: &Barred) {
        if let Some(error) = &mut self.error
            && error.kind == FailureKind::Token
            && let Some(view) = barred.at_login()
        {
            error.bar(view.clone());
        }
        self.barred = barred.views();
    }

    /// Text in the report was masked when built; what remains are places with raw values.
    pub fn without(mut self, vaulted: &Redactor) -> Self {
        let clean = |pairs: Vec<Pair>| {
            pairs
                .into_iter()
                .map(|pair| pair.without(vaulted))
                .collect()
        };
        self.hops = self
            .hops
            .into_iter()
            .map(|hop| hop.without(vaulted))
            .collect();
        self.response = self.response.map(|response| ResponseView {
            headers: clean(response.headers),
            trailers: clean(response.trailers),
            ..response
        });
        self.visualizer = self.visualizer.map(|view| view.without(vaulted));
        self
    }
}

impl VisualizerView {
    pub fn without(self, hidden: &Redactor) -> Self {
        Self {
            template: hidden.known(&self.template).into_owned(),
            data: hidden.known_value(self.data),
            options: hidden.known_value(self.options),
        }
    }
}

/// The engine reports missing variables only as a note, so read the names back from it.
fn missing_variables(warnings: &[String]) -> Vec<String> {
    let names = |warning: &String| {
        if let Some(list) = warning.strip_prefix("undeclared variables: ") {
            return Some(list.split(", ").map(str::to_owned).collect());
        }
        // Vault item names may contain commas, so split at the start of each `vault:name`.
        let list = warning.strip_prefix("no usable vault item for: vault:")?;
        let names = list.split(", vault:").map(|name| format!("vault:{name}"));
        Some(names.collect::<Vec<_>>())
    };
    warnings.iter().filter_map(names).flatten().collect()
}

impl ResponseView {
    fn of(exchange: &Exchange, redactor: &Redactor) -> Self {
        let response = exchange.response();
        let mime = mime(&response.headers);
        Self {
            status: response.status,
            reason: reason(response),
            version: response.version.to_string(),
            headers: Pair::received(&response.headers, redactor),
            trailers: Pair::received(&response.trailers, redactor),
            language: ContentKind::guess(&mime, &response.body),
            mime,
            size: response.body.len() as u64,
            header_bytes: response.header_bytes,
            body_bytes: response.body_bytes,
            decode_error: response.decode_error.clone(),
            cut: None,
        }
    }
}

/// HTTP/2 sends no reason phrase, but users still want to see "OK".
fn reason(response: &Response) -> String {
    match response.reason.as_str() {
        "" => reason_phrase(response.status).to_owned(),
        reason => reason.to_owned(),
    }
}

pub(crate) fn mime(headers: &Headers) -> String {
    let value = headers.get("content-type").unwrap_or_default();
    let essence = value.split(';').next().unwrap_or_default();
    essence.trim().to_ascii_lowercase()
}

impl HopView {
    /// The exchange of a gRPC call, so the Network view shows it like a request's.
    pub(crate) fn called(answer: &Answer, redactor: &Redactor) -> Self {
        let url = answer.url.to_string();
        let masked = redactor.url(&url);
        let spent = |part: Option<Duration>| part.unwrap_or_default();
        let opening = spent(answer.dns) + spent(answer.tcp) + spent(answer.tls);
        let answered = answer.first_byte.unwrap_or(answer.total).max(opening);
        Self {
            method: "POST".into(),
            masked_url: (masked != url).then_some(masked),
            url,
            version: "HTTP/2".into(),
            headers: Pair::sent(&answer.sent, redactor),
            response: Some(HopResponse {
                status: 200,
                reason: "OK".into(),
                version: "HTTP/2".into(),
                headers: Pair::received(&answer.headers, redactor),
                ..HopResponse::default()
            }),
            timings: TimingsView {
                dns: answer.dns.map(millis),
                tcp: answer.tcp.map(millis),
                tls: answer.tls.map(millis),
                wait: millis(answered - opening),
                download: millis(answer.total.saturating_sub(answered)),
                total: millis(answer.total),
                ..TimingsView::default()
            },
            connection: answer
                .connection
                .as_ref()
                .map(|connection| ConnectionView::of(connection, &answer.url.host)),
            ..Self::default()
        }
    }

    pub fn of(hop: &Hop, redactor: &Redactor) -> Self {
        let request = &hop.request;
        let url = request.url.to_string();
        Self {
            method: request.method.clone(),
            masked_url: Some(redactor.url(&url)).filter(|masked| *masked != url),
            url,
            version: request.version.to_string(),
            headers: Pair::sent(&request.headers, redactor),
            header_bytes: request.header_bytes,
            body_bytes: request.body_bytes,
            body: BodyPreview::of(&request.body, PREVIEW).hide(|text| redactor.body(text)),
            response: hop.response.as_ref().map(|response| HopResponse {
                status: response.status,
                reason: reason(response),
                version: response.version.to_string(),
                headers: Pair::received(&response.headers, redactor),
                header_bytes: response.header_bytes,
                body_bytes: response.body_bytes,
                body: BodyPreview::cut(&response.body, response.body.len() as u64, PREVIEW)
                    .hide(|text| redactor.body(text)),
            }),
            timings: TimingsView::of(&hop.timings),
            connection: hop
                .connection
                .as_ref()
                .map(|connection| ConnectionView::of(connection, &request.url.host)),
            refused_cookies: hop
                .refused_cookies
                .iter()
                .map(|cookie| RefusedCookieView {
                    name: cookie.name.clone(),
                    reason: cookie.reason.clone(),
                })
                .collect(),
        }
    }

    pub fn without(mut self, vaulted: &Redactor) -> Self {
        let clean = |pairs: Vec<Pair>| {
            pairs
                .into_iter()
                .map(|pair| pair.without(vaulted))
                .collect()
        };
        self.url = vaulted.known(&self.url).into_owned();
        self.masked_url = self.masked_url.filter(|masked| *masked != self.url);
        self.headers = clean(self.headers);
        self.body = self.body.without(vaulted);
        self.response = self.response.map(|response| HopResponse {
            headers: clean(response.headers),
            body: response.body.without(vaulted),
            ..response
        });
        self
    }
}

impl BodyPreview {
    pub fn of(body: &Body, limit: usize) -> Self {
        let mut start = vec![];
        for part in body.parts() {
            match part {
                s1post_core::Part::Bytes(bytes) => start.extend_from_slice(bytes),
                // Do not read a whole file just to preview.
                s1post_core::Part::File { path, .. } => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    start.extend(format!("<content of file {name}>").into_bytes());
                }
            }
            if start.len() > limit {
                break;
            }
        }
        Self::cut(&start, body.len(), limit)
    }

    fn cut(bytes: &[u8], total: u64, limit: usize) -> Self {
        let truncated = bytes.len() > limit;
        let head = &bytes[..bytes.len().min(limit)];
        let valid = match std::str::from_utf8(head) {
            Ok(text) => Some(text),
            Err(error) if error.error_len().is_none() => {
                std::str::from_utf8(&head[..error.valid_up_to()]).ok()
            }
            Err(_) => None,
        };
        Self {
            text: valid.map(str::to_owned),
            masked: None,
            bytes: total,
            truncated,
        }
    }

    pub fn without(mut self, vaulted: &Redactor) -> Self {
        self.text = self.text.map(|text| vaulted.known(&text).into_owned());
        self.masked = self
            .masked
            .filter(|masked| self.text.as_ref() != Some(masked));
        self
    }

    fn hide(mut self, redact: impl Fn(&str) -> String) -> Self {
        let masked = self.text.as_deref().map(redact);
        self.masked = masked.filter(|masked| self.text.as_ref() != Some(masked));
        self
    }
}

impl TimingsView {
    fn of(timings: &Timings) -> Self {
        Self {
            started_at: timings
                .started_at
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as i64),
            dns: timings.dns.map(millis),
            tcp: timings.tcp.map(millis),
            tls: timings.tls.map(millis),
            send: millis(timings.send),
            wait: millis(timings.wait),
            download: millis(timings.download),
            total: millis(timings.total),
        }
    }
}

impl ConnectionView {
    fn of(connection: &Connection, host: &str) -> Self {
        Self {
            local: connection.local.map(|address| address.to_string()),
            remote: connection.remote.map(|address| address.to_string()),
            reused: connection.reused,
            proxy: connection.proxy.clone(),
            tls: connection.tls.as_ref().map(|tls| TlsView::of(tls, host)),
            mock: connection.mock.clone(),
        }
    }
}

impl TlsView {
    fn of(tls: &TlsInfo, host: &str) -> Self {
        Self {
            version: tls.version.clone(),
            cipher: tls.cipher.clone(),
            alpn: tls.alpn.clone(),
            verify_error: tls.verify_error.clone(),
            certificates: chain(&tls.certificates, host, now() / 1000),
            client: tls.client.as_ref().map(|client| ClientAuthView {
                certificate: client
                    .certificate
                    .as_ref()
                    .map(|cert| own(cert, now() / 1000)),
            }),
        }
    }
}

impl TestView {
    /// Like `of` for a whole run, saying which row produced each Tests table test.
    pub(crate) fn list(tests: &[TestReport], owners: &Owners, redactor: &Redactor) -> Vec<Self> {
        let rows = owners.rows_behind(tests.iter().map(|test| {
            // The table only runs after the response.
            (test.phase == Phase::Test).then_some((test.owner.as_str(), test.result.name.as_str()))
        }));
        tests
            .iter()
            .zip(rows)
            .map(|(test, row)| {
                let view = Self::of(test, owners, redactor);
                let Some(row) = row else { return view };
                Self {
                    row: Some(row.key().to_owned()),
                    // With same-named levels the name cannot tell which, but the row can.
                    owner_id: row.owner_id().map(str::to_owned),
                    ..view
                }
            })
            .collect()
    }

    pub(crate) fn of(test: &TestReport, owners: &Owners, redactor: &Redactor) -> Self {
        let TestReport {
            phase,
            owner,
            result,
        } = test;
        let hidden = |text: &str| redactor.text(text).into_owned();
        let (state, message, line) = match &result.status {
            TestStatus::Passed => (TestState::Passed, None, None),
            TestStatus::Failed(error) => (
                TestState::Failed,
                Some(hidden(&message(error))),
                owner::line(error),
            ),
            TestStatus::Skipped => (TestState::Skipped, None, None),
        };
        let phase = ScriptPhase::from(*phase);
        let check = phase == ScriptPhase::AfterResponse && owners.is_check(owner, &result.name);
        Self {
            name: hidden(&result.name),
            state,
            message,
            phase,
            owner: owner.clone(),
            owner_id: owners.id(owner),
            // Lines inside the generated block are not in the script the user sees.
            line: line.filter(|_| !check),
            check,
            row: None,
        }
    }
}

impl From<Phase> for ScriptPhase {
    fn from(phase: Phase) -> Self {
        match phase {
            Phase::PreRequest => Self::BeforeRequest,
            Phase::Test | Phase::Mock => Self::AfterResponse,
        }
    }
}

/// `AssertionError` only repeats that the test failed, so drop it for readability.
fn message(error: &ScriptError) -> String {
    match error.name.as_str() {
        "AssertionError" => error.message.clone(),
        name => format!("{name}: {}", error.message),
    }
}

impl ScriptProblem {
    pub(crate) fn of(failure: &ScriptFailure, owners: &Owners, redactor: &Redactor) -> Self {
        let ScriptFailure {
            phase,
            owner,
            error,
        } = failure;
        let hidden = |text: &str| redactor.text(text).into_owned();
        Self {
            phase: (*phase).into(),
            owner: owner.clone(),
            owner_id: owners.id(owner),
            line: owner::line(error),
            name: error.name.clone(),
            message: hidden(&error.message),
            stack: error.stack.as_deref().map(hidden),
        }
    }
}

pub(crate) fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
