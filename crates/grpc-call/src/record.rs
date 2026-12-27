//! Sổ của một stream: những gì đã qua, và lời gọi kết thúc ra sao.

use std::collections::{BTreeSet, VecDeque};

use s1post_core::Headers;
use s1post_grpc::{json, status};
use s1post_http::HttpError;

use crate::{view::ClosedBy, wire};

/// Body của kết quả giữ nhiều nhất chừng này tin và chừng này byte, bỏ tin cũ nhất.
const KEPT_MESSAGES: usize = 1000;
const KEPT_BYTES: usize = 50 << 20;

/// Những gì đã qua stream tới lúc này. Đọc được cả khi lời gọi bị hủy giữa chừng.
#[derive(Default)]
pub struct Record {
    pub sent: u32,
    pub sent_bytes: u64,
    pub received: u32,
    pub received_bytes: u64,
    pub kept: VecDeque<String>,
    kept_bytes: usize,
    pub dropped: u32,
    /// Số field server gửi mà định nghĩa không có.
    pub unknown: BTreeSet<u32>,
    /// Số tin nhận không đọc được theo định nghĩa.
    pub undecoded: u32,
    pub headers: Headers,
    pub first_byte: Option<std::time::Duration>,
}

impl Record {
    /// Ghi một tin vừa nhận, `size` là số byte của nó trên dây.
    pub fn keep(&mut self, written: json::Written, size: u64) {
        self.received += 1;
        self.received_bytes += size;
        self.unknown.extend(written.unknown);
        self.kept_bytes += written.text.len();
        self.kept.push_back(written.text);
        while self.kept.len() > KEPT_MESSAGES
            || (self.kept_bytes > KEPT_BYTES && self.kept.len() > 1)
        {
            let gone = self.kept.pop_front().map_or(0, |text| text.len());
            self.kept_bytes -= gone;
            self.dropped += 1;
        }
    }
}

/// Lời gọi kết thúc ra sao.
pub struct End {
    pub code: u32,
    pub message: String,
    pub details: Vec<u8>,
    pub trailers: Headers,
    pub by: ClosedBy,
    /// Kết nối hỏng ở tầng TLS: lời gọi coi như không tới được server.
    pub failed: Option<HttpError>,
}

impl End {
    pub fn new(by: ClosedBy, code: u32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: vec![],
            trailers: Headers::new(),
            by,
            failed: None,
        }
    }
}

/// Tách phần trạng thái khỏi metadata khi server gửi chung một bộ header.
pub fn split(headers: &Headers) -> (Headers, Headers) {
    let mut trailers = Headers::new();
    let mut metadata = Headers::new();
    for header in headers.iter() {
        let target = if header.name.starts_with("grpc-") {
            &mut trailers
        } else {
            &mut metadata
        };
        target.push(&header.name, &header.value);
    }
    (trailers, metadata)
}

pub fn end(trailers: Headers) -> End {
    let Some(reported) = wire::reported(&trailers) else {
        let mut end = End::new(
            ClosedBy::Server,
            status::UNKNOWN,
            "server kết thúc mà không gửi trạng thái",
        );
        end.trailers = trailers;
        return end;
    };
    End {
        code: reported.code,
        message: reported.message,
        details: reported.details,
        trailers,
        by: ClosedBy::Server,
        failed: None,
    }
}
