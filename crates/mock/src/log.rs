//! Nhật ký lời gọi: thứ mock kể lại cho nơi đang chạy nó, luôn ở dạng đã che.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::examples::Candidate;

/// Mỗi body trong nhật ký giữ tối đa chừng này.
pub const KEPT_BODY: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum CallKind {
    #[default]
    Call,
    /// Việc mock tự làm, ví dụ trả lời câu hỏi CORS của trình duyệt.
    System,
    /// Code của mock in ra, chấm test hay báo lỗi.
    Script,
    /// Code đổi `pm.state`.
    State,
}

impl CallKind {
    /// Tên lưu trong nhật ký.
    pub fn name(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::System => "system",
            Self::Script => "script",
            Self::State => "state",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CallRecord {
    #[ts(type = "number")]
    pub seq: u64,
    /// Mili giây từ 1970.
    #[ts(type = "number")]
    pub at: u64,
    pub kind: CallKind,
    pub method: String,
    /// Kèm phần sau dấu `?`.
    pub path: String,
    /// 0 khi không trả lời.
    pub status: u16,
    pub elapsed_ms: u32,
    pub example: Option<ExampleRef>,
    pub scenario: String,
    /// Lỗi giả đã áp.
    pub fault: Option<String>,
    /// Một câu nói vì sao kết quả như vậy.
    pub note: Option<String>,
    pub score: Option<i32>,
    /// Bỏ trống khi lời gọi tới dồn dập quá mức ghi kịp.
    pub detail: Option<CallDetail>,
    /// Số thứ tự của lời gọi mà dòng `script` hay `state` này thuộc về.
    #[ts(type = "number | null")]
    pub call: Option<u64>,
}

/// Đếm nhanh các lời gọi của một lần chạy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockCounts {
    pub total: u32,
    pub matched: u32,
    pub unmatched: u32,
    pub faulted: u32,
    /// Số lời gọi không ghi kịp.
    pub dropped: u32,
    /// Số lần gọi của từng request.
    pub requests: BTreeMap<String, u32>,
}

impl MockCounts {
    pub fn add(&mut self, call: &CallRecord) {
        if call.kind != CallKind::Call {
            return;
        }
        self.total += 1;
        match &call.example {
            Some(example) => {
                self.matched += 1;
                *self.requests.entry(example.request.clone()).or_default() += 1;
            }
            None if call.status == 404 => self.unmatched += 1,
            None => {}
        }
        self.faulted += u32::from(call.fault.is_some());
    }
}

/// Ví dụ đã được dùng để trả lời.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExampleRef {
    pub request: String,
    pub example: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CallDetail {
    pub request: Message,
    pub response: Message,
    pub candidates: Vec<Candidate>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Message {
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// `body` là base64 vì không phải chữ.
    pub base64: bool,
    /// Chỉ giữ phần đầu.
    pub cut: bool,
}

/// Lời gọi còn nguyên giá trị bí mật. Chỉ nằm trong bộ nhớ của mock đang chạy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawCall {
    pub path: String,
    pub request: Message,
    pub response: Message,
}

/// Che giá trị bí mật trước khi lời gọi rời khỏi mock.
pub trait Mask: Send + Sync {
    /// Một header hoặc tham số.
    fn field(&self, name: &str, value: &str) -> String;
    fn url(&self, url: &str) -> String;
    fn body(&self, text: &str) -> String;
}

/// Nơi nhận nhật ký. Không được chặn, vì gọi ngay trên đường trả lời.
pub trait Watcher: Send + Sync {
    fn record(&self, call: CallRecord);

    /// Một chương trình khác trên máy, có đúng token, xin mock dừng.
    fn stop_asked(&self) {}
}
