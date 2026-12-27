//! Script và những gì nó nhìn thấy.

use std::time::Duration;

use bytes::Bytes;
use s1post_core::{Headers, Scopes};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    PreRequest,
    Test,
    /// Code của một mock: chạy mãi, nhận từng request qua [`crate::Host::mock_wait`]. [`Context::request`]
    /// lúc này là thiết lập của mock, ví dụ `{ "port": 4500 }`.
    Mock,
}

#[derive(Clone, Debug)]
pub struct Script {
    pub phase: Phase,
    pub source: String,
    /// Tên hiện trong stack trace, để người dùng biết lỗi ở script nào.
    pub name: String,
    pub context: Context,
    pub timeout: Option<Duration>,
}

/// Những gì script nhìn thấy.
#[derive(Clone, Debug)]
pub struct Context {
    pub request_id: String,
    pub request_name: String,
    /// Bắt đầu từ 0.
    pub iteration: u32,
    pub iteration_count: u32,
    /// Tên các cấp từ collection xuống tới request, cho `pm.execution.location`.
    pub location: Vec<String>,
    /// Tên collection, folder hoặc request chứa script này, cho `pm.execution.location.current`.
    pub owner: String,
    pub scopes: Scopes,
    /// Request ở dạng JSON v2.1, còn nguyên `{{biến}}` khi chạy trước lúc gửi.
    pub request: Value,
    pub response: Option<ResponseView>,
    /// Cookie của URL vừa gửi.
    pub cookies: Vec<CookieView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResponseView {
    pub status: u16,
    pub reason: String,
    pub headers: Headers,
    pub body: Bytes,
    pub time_ms: u64,
    /// Số byte body trên dây.
    pub size: u64,
}

/// Thời điểm tính bằng giây từ 1970.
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
