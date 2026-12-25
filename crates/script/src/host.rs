//! Ranh giới giữa script và phần còn lại của chương trình.

use std::fmt;

use async_trait::async_trait;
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

    /// Gọi ngay khi một test có kết quả.
    fn test(&self, _result: &TestResult) {}

    /// `pm.sendRequest`. `request` ở dạng JSON v2.1.
    async fn send_request(&self, request: Value) -> Result<SendReply, HostError>;

    /// `pm.execution.runRequest`. `None` khi request đó tự bỏ qua.
    async fn run_request(
        &self,
        name_or_id: String,
        variables: Map<String, Value>,
    ) -> Result<Option<SendReply>, HostError>;

    async fn cookies(&self, call: CookieCall) -> Result<Vec<CookieView>, HostError>;

    /// Trả về giá trị secret với `Get`, `None` với hai lệnh còn lại hoặc khi không có secret.
    async fn vault(&self, call: VaultCall) -> Result<Option<String>, HostError>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct SendReply {
    pub response: ResponseView,
    pub cookies: Vec<CookieView>,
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

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct HostError {
    /// Mã kiểu Node như `ECONNREFUSED`, gắn vào `error.code` trong script.
    pub code: Option<String>,
    pub message: String,
}
