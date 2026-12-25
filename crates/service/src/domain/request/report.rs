//! Kết quả một lần gửi, ở dạng giao diện hiện được. Body đầy đủ của response không nằm ở đây: nó ở
//! lại phía Rust và giao diện xin từng phần qua `response.*`.

use std::time::{Duration, UNIX_EPOCH};

use s1post_core::{Body, Connection, Exchange, Header, Headers, Hop, Response, Timings, TlsInfo};
use s1post_local::now;
use s1post_runner::{ItemOutcome, ItemReport, Redactor, ScriptFailure, TestReport, reason_phrase};
use s1post_script::{Phase, ScriptError, TestStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    certificate::{CertificateView, chain},
    failure::Failure,
    owner::{self, Owners},
};

/// Phần đầu của body được chép kèm theo mỗi lượt gửi, đủ để xem trong console.
pub(crate) const PREVIEW: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SendState {
    #[default]
    Answered,
    /// Không nhận được response, xem `error`.
    Failed,
    /// Request còn sai nên chưa gửi gì, xem `error`.
    NotSent,
    /// Script gọi `pm.execution.skipRequest()`.
    Skipped,
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SendReport {
    /// Tên của response trong bộ nhớ, dùng để đọc body.
    pub id: String,
    /// Dòng lịch sử của lần gửi này. `null` khi lịch sử đang tắt.
    pub history: Option<i64>,
    pub at: i64,
    pub state: SendState,
    pub error: Option<Failure>,
    pub response: Option<ResponseView>,
    /// Mọi lượt đi về, kể cả chuyển hướng và lượt hỏi đường để đăng nhập.
    pub hops: Vec<HopView>,
    pub tests: Vec<TestView>,
    pub script_errors: Vec<ScriptProblem>,
    pub warnings: Vec<String>,
    /// Tên các biến có trong request mà chưa nơi nào khai báo.
    pub missing_variables: Vec<String>,
    pub visualizer: Option<VisualizerView>,
    /// Mili giây từ lúc gửi tới lúc nhận xong, không tính thời gian chạy script.
    pub elapsed: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct Pair {
    pub name: String,
    pub value: String,
    /// Giao diện che giá trị này tới khi người dùng bấm xem.
    pub secret: bool,
}

impl Pair {
    /// Các header app gửi đi.
    pub fn sent(headers: &Headers, redactor: &Redactor) -> Vec<Self> {
        Self::list(headers, |header| {
            redactor.header(&header.name, &header.value) != header.value
        })
    }

    /// Các header server trả về. `Set-Cookie` không tính là bí mật, vì người dùng mở response ra
    /// chính là để xem nó. Địa chỉ chuyển hướng thì có: OAuth trả token về trong đó.
    fn received(headers: &Headers, redactor: &Redactor) -> Vec<Self> {
        Self::list(headers, |header| {
            let shown = match header.name.to_ascii_lowercase().as_str() {
                "location" | "content-location" => redactor.url(&header.value),
                _ => redactor.text(&header.value).into_owned(),
            };
            shown != header.value
        })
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
    /// Loại nội dung, viết thường và không kèm tham số.
    pub mime: String,
    pub language: ContentKind,
    /// Số byte của body sau khi giải nén.
    pub size: u64,
    /// Số byte thật sự đi qua mạng.
    pub header_bytes: u64,
    pub body_bytes: u64,
    /// Vì sao không giải nén được. Lúc đó body là byte thô.
    pub decode_error: Option<String>,
}

/// Cách hiện một nội dung.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ContentKind {
    Json,
    Xml,
    Html,
    JavaScript,
    Css,
    #[default]
    Text,
    Image,
    Audio,
    Video,
    Pdf,
    Binary,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HopView {
    pub method: String,
    pub url: String,
    /// `url` sau khi che. `null` khi trong URL không có gì phải che.
    pub masked_url: Option<String>,
    pub version: String,
    pub headers: Vec<Pair>,
    pub header_bytes: u64,
    /// Số byte của body đã đi qua mạng.
    pub body_bytes: u64,
    pub body: BodyPreview,
    /// `null` khi lỗi xảy ra trước khi có response.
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
    /// `null` khi nội dung không phải là chữ.
    pub text: Option<String>,
    /// `text` sau khi che. `null` khi không có gì phải che.
    pub masked: Option<String>,
    pub bytes: u64,
    /// `text` chỉ là phần đầu.
    pub truncated: bool,
}

/// Mili giây của từng chặng. `null` khi chặng đó không xảy ra, ví dụ dùng lại kết nối.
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
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct TlsView {
    pub version: String,
    pub cipher: String,
    pub alpn: Option<String>,
    pub verify_error: Option<String>,
    /// Chứng chỉ của server đứng đầu.
    pub certificates: Vec<CertificateView>,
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
    /// Tên collection, folder hoặc request chứa script.
    pub owner: String,
    /// `null` khi không rõ là nơi nào, ví dụ hai nơi trùng tên.
    pub owner_id: Option<String>,
    /// Dòng làm test hỏng, tính từ 1.
    pub line: Option<u32>,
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

/// Request sẽ được gửi, chưa chạy script.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct PreviewView {
    pub method: String,
    pub url: String,
    pub headers: Vec<PreviewHeader>,
    pub body: BodyPreview,
    pub warnings: Vec<String>,
    /// Vì sao request này chưa gửi được.
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct PreviewHeader {
    pub name: String,
    pub value: String,
    pub secret: bool,
    /// App tự thêm, người dùng không gõ.
    pub auto: bool,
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
        let test = |test: &TestReport| TestView::of(test, owners, redactor);
        let problem = |failure: &ScriptFailure| ScriptProblem::of(failure, owners, redactor);
        let hidden = |text: &String| redactor.text(text).into_owned();
        let mut report = Self {
            id,
            at,
            hops,
            tests: item.tests.iter().map(test).collect(),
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
        match &item.outcome {
            ItemOutcome::Answered(exchange) => {
                report.elapsed = millis(exchange.total_time());
                report.response = Some(ResponseView::of(exchange, redactor));
            }
            ItemOutcome::Failed(error) => {
                report.state = SendState::Failed;
                report.elapsed = error.hops.iter().map(|hop| millis(hop.timings.total)).sum();
                report.error = Some(Failure::of(error, redactor));
            }
            ItemOutcome::NotSent(reason) => {
                report.state = SendState::NotSent;
                report.error = Some(Failure::not_sent(&redactor.text(reason)));
            }
            ItemOutcome::Skipped | ItemOutcome::Preview(_) => report.state = SendState::Skipped,
        }
        report
    }
}

/// Engine chỉ báo biến thiếu bằng một lời nhắc, nên phải đọc lại tên từ đó.
fn missing_variables(warnings: &[String]) -> Vec<String> {
    let names = |warning: &String| {
        let list = warning.strip_prefix("biến chưa khai báo: ")?;
        Some(list.split(", ").map(str::to_owned).collect::<Vec<_>>())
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
        }
    }
}

/// HTTP/2 không gửi phần chữ của mã trạng thái, nhưng người dùng vẫn muốn thấy "OK".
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

impl ContentKind {
    /// Theo loại nội dung server khai. Không khai hoặc khai chung chung thì nhìn vào nội dung.
    pub fn guess(mime: &str, body: &[u8]) -> Self {
        let (kind, detail) = mime.split_once('/').unwrap_or_default();
        let ends = |suffix: &str| detail == suffix || detail.ends_with(&format!("+{suffix}"));
        match kind {
            "image" if detail != "svg+xml" => return Self::Image,
            "audio" => return Self::Audio,
            "video" => return Self::Video,
            _ => {}
        }
        if ends("json") || detail.ends_with("json") {
            Self::Json
        } else if detail == "html" || detail == "xhtml+xml" {
            Self::Html
        } else if ends("xml") {
            Self::Xml
        } else if detail.contains("javascript") || detail == "ecmascript" {
            Self::JavaScript
        } else if detail == "css" {
            Self::Css
        } else if detail == "pdf" {
            Self::Pdf
        } else {
            Self::sniff(body)
        }
    }

    fn sniff(body: &[u8]) -> Self {
        let head = &body[..body.len().min(1024)];
        let start = head.trim_ascii_start();
        match start.first() {
            _ if head.starts_with(b"%PDF-") => Self::Pdf,
            _ if head.contains(&0) => Self::Binary,
            Some(b'{' | b'[') if serde_json::from_slice::<serde::de::IgnoredAny>(body).is_ok() => {
                Self::Json
            }
            Some(b'<') => {
                let text = String::from_utf8_lossy(start).to_ascii_lowercase();
                if text.starts_with("<!doctype html") || text.starts_with("<html") {
                    Self::Html
                } else {
                    Self::Xml
                }
            }
            _ if std::str::from_utf8(head).is_ok_or_cut() => Self::Text,
            _ => Self::Binary,
        }
    }
}

trait CutText {
    /// Đúng UTF-8, hoặc chỉ sai vì đoạn cắt rơi vào giữa một chữ.
    fn is_ok_or_cut(&self) -> bool;
}

impl CutText for Result<&str, std::str::Utf8Error> {
    fn is_ok_or_cut(&self) -> bool {
        self.as_ref()
            .map_or_else(|error| error.error_len().is_none(), |_| true)
    }
}

impl HopView {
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
                    .hide(|text| redactor.text(text).into_owned()),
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
}

impl BodyPreview {
    pub fn of(body: &Body, limit: usize) -> Self {
        let mut start = vec![];
        for part in body.parts() {
            match part {
                s1post_core::Part::Bytes(bytes) => start.extend_from_slice(bytes),
                // Không đọc cả file chỉ để xem trước.
                s1post_core::Part::File { path, .. } => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    start.extend(format!("<nội dung file {name}>").into_bytes());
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
        }
    }
}

impl TestView {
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
        Self {
            name: hidden(&result.name),
            state,
            message,
            phase: (*phase).into(),
            owner: owner.clone(),
            owner_id: owners.id(owner),
            line,
        }
    }
}

impl From<Phase> for ScriptPhase {
    fn from(phase: Phase) -> Self {
        match phase {
            Phase::PreRequest => Self::BeforeRequest,
            Phase::Test => Self::AfterResponse,
        }
    }
}

/// `AssertionError` chỉ nhắc lại rằng test hỏng, nên bỏ đi cho dễ đọc.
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
