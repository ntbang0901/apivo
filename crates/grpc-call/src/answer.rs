//! Gói những gì đã qua stream thành kết quả của lời gọi.

use std::time::Duration;

use bytes::Bytes;
use s1post_core::Headers;
use s1post_grpc::{MethodKind, Schema, status};

use crate::{
    record::{End, Record},
    view::{ClosedBy, Detail, Hint, Outcome},
    wire,
};

/// Dòng cuối của luồng.
pub fn closing(ended: &End, deadline: Option<Duration>) -> String {
    match ended.by {
        ClosedBy::Server => format!("Server đóng: {} {}", ended.code, status::name(ended.code)),
        ClosedBy::You => "Bạn đã hủy".into(),
        ClosedBy::Deadline => {
            let millis = deadline.unwrap_or_default().as_millis();
            format!("Hết hạn {millis} ms, app đóng luồng")
        }
        ClosedBy::Network => format!("Mất kết nối: {}", ended.message),
        ClosedBy::App => format!("App đóng luồng: {}", ended.message),
    }
}

/// Những điều người dùng nên biết về các tin đã nhận.
pub fn notes(record: &Record) -> Vec<String> {
    let mut notes = vec![];
    if !record.unknown.is_empty() {
        let numbers: Vec<_> = record.unknown.iter().map(u32::to_string).collect();
        notes.push(format!(
            "server gửi field số {} mà định nghĩa không có; thử tải lại định nghĩa",
            numbers.join(", ")
        ));
    }
    if record.undecoded > 0 {
        notes.push(format!(
            "{} tin không đọc được theo định nghĩa nên hiện byte thô; thử tải lại định nghĩa",
            record.undecoded
        ));
    }
    notes
}

/// Server trả một tin thì body là tin đó; trả luồng thì body là mảng các tin còn giữ.
pub fn body(kind: MethodKind, record: &Record) -> Bytes {
    if !kind.server_streams() {
        return record.kept.back().cloned().unwrap_or_default().into();
    }
    if record.kept.is_empty() {
        return Bytes::from_static(b"[]");
    }
    let mut text = String::from("[");
    for (at, message) in record.kept.iter().enumerate() {
        text.push_str(if at == 0 { "\n" } else { ",\n" });
        text.push_str(message);
    }
    text.push_str("\n]");
    text.into()
}

pub fn outcome(kind: MethodKind, ended: End, record: &Record, schema: &Schema) -> Outcome {
    let hint = match ended.message.as_str() {
        wire::NEEDS_TLS => Some(Hint::UseTls),
        _ => None,
    };
    let listed = |headers: &Headers| {
        wire::pairs(headers)
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect()
    };
    let details = status::details(&ended.details, Some(schema));
    Outcome {
        kind: Some(kind),
        code: ended.code,
        name: status::name(ended.code).into(),
        explain: status::explain(ended.code).into(),
        message: ended.message,
        details: details
            .into_iter()
            .map(|detail| Detail {
                kind: detail.kind,
                json: detail.json,
            })
            .collect(),
        metadata: listed(&record.headers),
        trailers: listed(&ended.trailers),
        sent: record.sent,
        received: record.received,
        sent_bytes: record.sent_bytes,
        received_bytes: record.received_bytes,
        dropped: record.dropped,
        closed_by: ended.by,
        hint,
    }
}
