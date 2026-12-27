use std::{
    fmt,
    sync::Arc,
    time::{Duration, SystemTime},
};

use s1post_core::{Auth, Exchange, Hop, Request, Scopes, Variable};
use s1post_http::{ProxyOverride, SendError};
use s1post_model::RequestDef;
use s1post_script::{LogLevel, Phase, ScriptError, TestResult, TestStatus, Visualizer};
use serde_json::Value;

use crate::{follow::Follower, plan::ItemInfo, vault::LoginSecrets};

/// Nơi nhận sự kiện: dòng lệnh, báo cáo, giao diện. Hàm này chạy ngay giữa lần chạy nên phải nhanh.
pub trait Listener: Send + Sync {
    fn on(&self, event: &Event);

    /// Như [`Listener::on`], kèm chỗ phát ra sự kiện. Khi nhiều request chạy cùng lúc thì sự kiện của chúng
    /// xen vào nhau, và chỉ `lane` cho biết cái nào đi với cái nào.
    fn on_lane(&self, _lane: Lane, event: &Event) {
        self.on(event);
    }

    /// Những giá trị có thể là bí mật, báo trước khi chúng kịp xuất hiện trong một sự kiện.
    fn reveal(&self, _found: Reveal<'_>) {}

    /// Nơi nhận dần response của chính request trong collection, khi muốn xem nó trước khi nhận xong.
    fn follower(&self) -> Option<Arc<dyn Follower>> {
        None
    }
}

/// Chỗ phát ra một sự kiện. Trong một chỗ, các request nối đuôi nhau chứ không chạy cùng lúc.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Lane {
    pub iteration: u32,
    /// Vị trí của request đang chạy cùng lúc với request khác trong cùng vòng.
    pub beside: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
pub enum Reveal<'a> {
    Scopes(&'a Scopes),
    /// Biến mà script vừa đặt.
    Variable(&'a Variable),
    /// Thông tin đăng nhập đã thay biến.
    Login(&'a Auth),
    /// Giá trị vừa lấy ra khỏi két.
    Secret(&'a str),
}

#[derive(Clone, Debug)]
pub enum Event {
    RunStarted {
        collection: String,
        iterations: u32,
        /// Số request mỗi vòng, chưa tính `setNextRequest`.
        requests: usize,
    },
    IterationStarted {
        iteration: u32,
    },
    ItemStarted {
        item: Arc<ItemInfo>,
        iteration: u32,
        attempt: u32,
    },
    /// Script in ra console.
    Console {
        item: Arc<ItemInfo>,
        level: LogLevel,
        values: Vec<Value>,
    },
    /// Một câu mà script hỏi dataset.
    Query {
        item: Arc<ItemInfo>,
        query: Arc<QueryReport>,
    },
    /// Lời nhắc của engine, ví dụ biến chưa khai báo.
    Warning {
        item: Option<Arc<ItemInfo>>,
        text: String,
    },
    /// Mọi lượt đi ra mạng, kể cả request do script gửi.
    Traffic {
        item: Arc<ItemInfo>,
        source: Source,
        result: Delivery,
    },
    Test {
        item: Arc<ItemInfo>,
        phase: Phase,
        result: TestResult,
    },
    /// Lần thử này hỏng và sẽ được làm lại. Kết quả của nó không tính vào báo cáo.
    ItemRetried(Arc<ItemReport>),
    ItemFinished(Arc<ItemReport>),
    IterationFinished {
        iteration: u32,
    },
}

#[derive(Debug)]
pub struct QueryReport {
    pub dataset: String,
    pub source: Option<String>,
    /// Như đã viết, chưa thay gì.
    pub sql: String,
    /// `None` khi câu hỏng.
    pub rows: Option<u64>,
    pub elapsed: Duration,
    pub error: Option<String>,
}

/// Một dòng cho nơi chỉ in được chữ.
impl fmt::Display for QueryReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.dataset, self.sql)?;
        match (&self.error, self.rows) {
            (Some(error), _) => write!(f, " → {error}"),
            (None, rows) => write!(f, " → {} dòng", rows.unwrap_or_default()),
        }
    }
}

pub type Delivery = Result<Arc<Exchange>, Arc<SendError>>;

/// Mọi lượt gửi và nhận, kể cả khi kết quả cuối là lỗi.
pub fn hops(result: &Delivery) -> Vec<&Hop> {
    match result {
        Ok(exchange) => exchange.hops().collect(),
        Err(error) => error.hops.iter().collect(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Chính request trong collection.
    Request,
    /// Lượt hỏi đường mà Digest và NTLM cần trước khi đăng nhập được.
    Login,
    /// `pm.sendRequest`.
    Script,
    /// Request đã lưu, do script gọi bằng `pm.execution.runRequest`.
    Nested,
    /// Bước lấy hoặc làm mới token trước khi gửi request.
    Token,
}

/// Mọi thứ đã xảy ra với một request trong một vòng lặp.
#[derive(Clone, Debug)]
pub struct ItemReport {
    pub item: Arc<ItemInfo>,
    /// Vị trí trong danh sách request của lần chạy, bắt đầu từ 0.
    pub position: usize,
    pub iteration: u32,
    /// Bắt đầu từ 1.
    pub attempt: u32,
    pub started_at: SystemTime,
    pub elapsed: Duration,
    /// Request đã thay biến ở dạng JSON v2.1, kèm các header đã gửi.
    pub request: Value,
    pub outcome: ItemOutcome,
    pub tests: Vec<TestReport>,
    pub scripts: ScriptCount,
    pub script_errors: Vec<ScriptFailure>,
    /// Số lượt `pm.sendRequest` đã xong, kể cả lượt hỏng.
    pub script_requests: u32,
    pub send_failures: Vec<SendFailure>,
    pub visualizer: Option<Visualizer>,
    pub warnings: Vec<String>,
}

/// Số script đã chạy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptCount {
    pub before_request: u32,
    pub test: u32,
}

#[derive(Clone, Debug)]
pub enum ItemOutcome {
    /// Script gọi `pm.execution.skipRequest()`.
    Skipped,
    /// Request còn sai nên không gửi, kèm lý do.
    NotSent(String),
    Failed(Arc<SendError>),
    Answered(Arc<Exchange>),
    /// Lời gọi không phải HTTP đã tới server.
    Called(Arc<crate::call::Answer>),
    /// Chế độ xem trước: request sẽ được gửi, và chính nó lúc đã thay biến mà chưa ký.
    Preview {
        request: Box<Request>,
        unsigned: Box<RequestDef>,
        login: LoginSecrets,
        /// Đường đã chọn cho nó, để lần xin token đi cùng đường.
        proxy: Option<ProxyOverride>,
    },
}

#[derive(Clone, Debug)]
pub struct TestReport {
    pub phase: Phase,
    /// Tên collection, folder hoặc request chứa script.
    pub owner: String,
    pub result: TestResult,
}

#[derive(Clone, Debug)]
pub struct ScriptFailure {
    pub phase: Phase,
    pub owner: String,
    pub error: ScriptError,
}

/// `pm.sendRequest` không có câu trả lời.
#[derive(Clone, Debug)]
pub struct SendFailure {
    pub phase: Phase,
    /// Method và URL.
    pub request: String,
    /// Mã kiểu Node như `ECONNREFUSED`.
    pub code: Option<&'static str>,
    pub reason: String,
}

impl ItemReport {
    /// Có test hỏng, script lỗi, hoặc không gửi được kể cả từ script. Mã HTTP 4xx, 5xx không tính là hỏng.
    pub fn failed(&self) -> bool {
        self.has_error() || self.failed_tests().next().is_some() || !self.send_failures.is_empty()
    }

    /// Không gửi được hoặc script lỗi. `pm.sendRequest` hỏng không tính ở đây, vì như Postman và Newman nó không làm
    /// lần chạy dừng sớm.
    pub(crate) fn has_error(&self) -> bool {
        self.error().is_some() || !self.script_errors.is_empty()
    }

    /// Lý do request không có câu trả lời.
    pub fn error(&self) -> Option<String> {
        match &self.outcome {
            ItemOutcome::NotSent(reason) => Some(reason.clone()),
            ItemOutcome::Failed(error) => Some(error.to_string()),
            ItemOutcome::Skipped
            | ItemOutcome::Answered(_)
            | ItemOutcome::Called(_)
            | ItemOutcome::Preview { .. } => None,
        }
    }

    pub fn exchange(&self) -> Option<&Arc<Exchange>> {
        match &self.outcome {
            ItemOutcome::Answered(exchange) => Some(exchange),
            _ => None,
        }
    }

    pub fn failed_tests(&self) -> impl Iterator<Item = &TestReport> {
        self.tests
            .iter()
            .filter(|test| matches!(test.result.status, TestStatus::Failed(_)))
    }
}
