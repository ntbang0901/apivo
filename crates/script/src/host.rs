//! Ranh giới giữa script và phần còn lại của chương trình.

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

/// Việc mà script nhờ bên ngoài làm.
#[async_trait]
pub trait Host: Send + Sync {
    /// Gọi ngay khi script in ra, theo đúng thứ tự.
    fn console(&self, level: LogLevel, values: Vec<Value>);

    /// `console.clear()`. Bên gọi không xóa được thì bỏ qua.
    fn console_clear(&self) {}

    /// Giá trị cho `{{tên}}` mà không biến nào có, cho `pm.variables.replaceIn`.
    fn named(&self, _name: &str) -> Option<String> {
        None
    }

    /// Gọi ngay khi script đặt một biến, trước mọi thứ script in ra sau đó.
    fn variable_set(&self, _variable: Variable) {}

    /// Gọi ngay khi một test có kết quả.
    fn test(&self, _result: &TestResult) {}

    /// `pm.sendRequest`. `request` ở dạng JSON v2.1.
    async fn send_request(&self, request: Value) -> Result<SendReply, HostError>;

    /// `pm.execution.runRequest`.
    async fn run_request(&self, call: RunCall) -> RunReply;

    async fn cookies(&self, call: CookieCall) -> Result<Vec<CookieView>, HostError>;

    /// Trả về giá trị secret với `Get`, `None` với hai lệnh còn lại hoặc khi không có secret.
    async fn vault(&self, call: VaultCall) -> Result<Option<String>, HostError>;

    /// `pm.datasets`. Trả về JSON mà script nhận nguyên như vậy.
    async fn dataset(&self, _call: DatasetCall) -> Result<Value, HostError> {
        Err(HostError {
            message: "ở đây không có dataset nào cho pm.datasets dùng".into(),
            ..HostError::default()
        })
    }

    /// [`crate::Phase::Mock`] chờ request kế tiếp: mô tả của nó và body.
    async fn mock_wait(&self) -> Result<(Value, Option<Bytes>), HostError> {
        Err(not_a_mock())
    }

    /// Việc code của mock làm ngay, như gửi câu trả lời hay đọc state. `bytes` là phần dữ liệu không
    /// phải chữ đi kèm.
    fn mock(&self, _operation: Value, _bytes: Option<Bytes>) -> Result<Value, HostError> {
        Err(not_a_mock())
    }
}

fn not_a_mock() -> HostError {
    HostError {
        message: "chỉ code của mock mới dùng được việc này".into(),
        ..HostError::default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DatasetCall {
    Open(Box<DatasetQuery>),
    /// Phần dòng kế tiếp của kết quả đã mở.
    Next {
        cursor: u32,
    },
    Close {
        cursor: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DatasetQuery {
    /// ID hoặc tên dataset.
    pub dataset: String,
    pub what: DatasetAsked,
    /// Giá trị cho các `?`.
    pub params: Vec<Value>,
    /// Biến tại lúc gọi, cho `{{tên}}` trong view đã lưu.
    pub scopes: Scopes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatasetAsked {
    /// ID hoặc tên view hay nguồn.
    View(String),
    /// SQL script tự viết, không được thay biến. `source` là hỏi thẳng CSDL của nguồn đó.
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
    /// Biến chỉ dành cho lần gọi này, thắng mọi biến khác.
    pub variables: Map<String, Value>,
    /// Biến tại lúc gọi, gồm cả những gì script vừa đặt.
    pub scopes: Scopes,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunReply {
    /// `None` khi request đó tự bỏ qua.
    pub reply: Result<Option<SendReply>, HostError>,
    /// Biến sau khi request đó chạy xong. Script đang gọi thấy thay đổi ở environment, collection và
    /// globals. Biến cục bộ của request con không lan ra ngoài.
    pub scopes: Scopes,
}

/// Các lệnh của `pm.cookies.jar()`. Lệnh đọc và ghi trả về cookie liên quan, lệnh xóa trả về rỗng.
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

/// Viết tay để giá trị secret không lọt vào log.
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
    /// Mã kiểu Node như `ECONNREFUSED`, gắn vào `error.code` trong script.
    pub code: Option<String>,
    pub message: String,
    /// Các trường khác của lỗi kiểu Node, như `syscall` và `hostname`.
    pub fields: Map<String, Value>,
}
