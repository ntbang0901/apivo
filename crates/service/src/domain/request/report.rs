//! Kết quả một lần gửi, ở dạng giao diện hiện được. Body đầy đủ của response không nằm ở đây: nó ở
//! lại phía Rust và giao diện xin từng phần qua `response.*`.

use std::time::{Duration, UNIX_EPOCH};

use s1post_core::{Body, Connection, Exchange, Header, Headers, Hop, Response, Timings, TlsInfo};
use s1post_http::{HttpError, SendError};
use s1post_runner::{ItemOutcome, ItemReport, Redactor, ScriptFailure, reason_phrase};
use s1post_script::{Phase, ScriptError, TestResult, TestStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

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
    pub visualizer: Option<VisualizerView>,
    /// Mili giây từ lúc gửi tới lúc nhận xong, không tính thời gian chạy script.
    pub elapsed: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Failure {
    /// Mã kiểu Node, ví dụ `ECONNREFUSED`.
    pub code: String,
    pub message: String,
    /// Người dùng nên thử gì.
    pub hint: Option<String>,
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
            redactor.field(&header.name, &header.value) != header.value
        })
    }

    /// Các header server trả về. `Set-Cookie` không tính là bí mật, vì người dùng mở response ra
    /// chính là để xem nó.
    fn received(headers: &Headers, redactor: &Redactor) -> Vec<Self> {
        Self::list(headers, |header| {
            !header.name.eq_ignore_ascii_case("set-cookie")
                && redactor.text(&header.value) != header.value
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
    pub version: String,
    pub headers: Vec<Pair>,
    pub header_bytes: u64,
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
#[serde(rename_all = "camelCase", default)]
pub struct CertificateView {
    pub subject: String,
    pub issuer: String,
    pub serial: String,
    /// Mili giây từ 1970.
    pub valid_from: i64,
    pub valid_to: i64,
    pub alt_names: Vec<String>,
    pub sha256: String,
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
    /// Tên collection, folder hoặc request chứa script.
    pub owner: String,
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
        redactor: &Redactor,
    ) -> Self {
        let mut report = Self {
            id,
            at,
            hops,
            tests: item
                .tests
                .iter()
                .map(|test| test_view(&test.result, &test.owner))
                .collect(),
            script_errors: item.script_errors.iter().map(script_problem).collect(),
            warnings: item.warnings.clone(),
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
                report.error = Some(Failure::of(error));
            }
            ItemOutcome::NotSent(reason) => {
                report.state = SendState::NotSent;
                report.error = Some(Failure {
                    code: "NOT_SENT".into(),
                    message: reason.clone(),
                    hint: None,
                });
            }
            ItemOutcome::Skipped | ItemOutcome::Preview(_) => report.state = SendState::Skipped,
        }
        report
    }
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
        Self {
            method: request.method.clone(),
            url: request.url.to_string(),
            version: request.version.to_string(),
            headers: Pair::sent(&request.headers, redactor),
            header_bytes: request.header_bytes,
            body: BodyPreview::of(&request.body, PREVIEW),
            response: hop.response.as_ref().map(|response| HopResponse {
                status: response.status,
                reason: reason(response),
                version: response.version.to_string(),
                headers: Pair::received(&response.headers, redactor),
                header_bytes: response.header_bytes,
                body_bytes: response.body_bytes,
                body: BodyPreview::cut(&response.body, response.body.len() as u64, PREVIEW),
            }),
            timings: TimingsView::of(&hop.timings),
            connection: hop.connection.as_ref().map(ConnectionView::of),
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
            bytes: total,
            truncated,
        }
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
    fn of(connection: &Connection) -> Self {
        Self {
            local: connection.local.map(|address| address.to_string()),
            remote: connection.remote.map(|address| address.to_string()),
            reused: connection.reused,
            proxy: connection.proxy.clone(),
            tls: connection.tls.as_ref().map(TlsView::of),
        }
    }
}

impl TlsView {
    fn of(tls: &TlsInfo) -> Self {
        Self {
            version: tls.version.clone(),
            cipher: tls.cipher.clone(),
            alpn: tls.alpn.clone(),
            verify_error: tls.verify_error.clone(),
            certificates: tls
                .certificates
                .iter()
                .map(|cert| CertificateView {
                    subject: cert.subject.clone(),
                    issuer: cert.issuer.clone(),
                    serial: cert.serial.clone(),
                    valid_from: cert.valid_from * 1000,
                    valid_to: cert.valid_to * 1000,
                    alt_names: cert.alt_names.clone(),
                    sha256: cert.sha256.clone(),
                })
                .collect(),
        }
    }
}

impl Failure {
    pub fn of(error: &SendError) -> Self {
        Self {
            code: error.error.code().into(),
            message: error.error.to_string(),
            hint: hint(&error.error).map(str::to_owned),
        }
    }
}

fn hint(error: &HttpError) -> Option<&'static str> {
    Some(match (error, error.code()) {
        (HttpError::Dns { .. }, _) => {
            "Kiểm tra tên miền có gõ đúng không, và máy có đang nối mạng hay VPN không."
        }
        (HttpError::Connect { .. }, "ECONNREFUSED") => {
            "Không có chương trình nào nghe ở cổng này. Kiểm tra server đã chạy chưa và số cổng."
        }
        (HttpError::Connect { .. }, _) => {
            "Không tới được máy chủ. Kiểm tra mạng, VPN, tường lửa và proxy."
        }
        (_, "ERR_SSL_WRONG_VERSION_NUMBER") => {
            "Server này có vẻ không dùng TLS. Thử đổi https:// thành http://."
        }
        (HttpError::Tls { .. }, _) => {
            "Nếu tin server này, có thể tắt kiểm tra chứng chỉ trong tab Cài đặt của request."
        }
        (HttpError::Proxy { .. }, _) => "Xem lại proxy trong Cài đặt.",
        (HttpError::Timeout { .. }, _) => {
            "Tăng giới hạn thời gian trong tab Cài đặt của request, hoặc đặt 0 để không giới hạn."
        }
        (HttpError::TooManyRedirects { .. }, _) => {
            "Server chuyển hướng vòng quanh. Tắt tự chuyển hướng để xem từng bước."
        }
        (HttpError::Protocol(_), _) => {
            "Có thể bật chấp nhận response sai chuẩn trong tab Cài đặt của request."
        }
        (HttpError::BodyTooLarge { .. }, _) => "Tăng giới hạn dung lượng response trong Cài đặt.",
        _ => return None,
    })
}

pub(crate) fn test_view(result: &TestResult, owner: &str) -> TestView {
    let (state, message) = match &result.status {
        TestStatus::Passed => (TestState::Passed, None),
        TestStatus::Failed(error) => (TestState::Failed, Some(message(error))),
        TestStatus::Skipped => (TestState::Skipped, None),
    };
    TestView {
        name: result.name.clone(),
        state,
        message,
        owner: owner.to_owned(),
    }
}

impl TestView {
    pub fn is_failed(&self) -> bool {
        self.state == TestState::Failed
    }
}

/// `AssertionError` chỉ nhắc lại rằng test hỏng, nên bỏ đi cho dễ đọc.
fn message(error: &ScriptError) -> String {
    match error.name.as_str() {
        "AssertionError" => error.message.clone(),
        name => format!("{name}: {}", error.message),
    }
}

pub(crate) fn script_problem(failure: &ScriptFailure) -> ScriptProblem {
    ScriptProblem {
        phase: match failure.phase {
            Phase::PreRequest => ScriptPhase::BeforeRequest,
            Phase::Test => ScriptPhase::AfterResponse,
        },
        owner: failure.owner.clone(),
        name: failure.error.name.clone(),
        message: failure.error.message.clone(),
        stack: failure.error.stack.clone(),
    }
}

pub(crate) fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
