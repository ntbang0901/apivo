//! Từ một lời gọi tới một câu trả lời.

use std::{cell::RefCell, sync::Arc, time::Duration};

use async_trait::async_trait;
use bytes::Bytes;
use s1post_store::{FaultEnd, MockScenario};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::{
    examples::{Example, Found, body::pairs, choose},
    log::ExampleRef,
    plan::Plan,
    template::Template,
};

/// Một lời gọi đã nhận đủ.
#[derive(Clone, Debug, Default)]
pub struct Incoming {
    pub method: String,
    /// Bắt đầu bằng `/`, còn nguyên mã hóa phần trăm.
    pub path: String,
    pub query: Option<String>,
    /// Tên viết thường.
    pub headers: Vec<(String, String)>,
    pub body: Bytes,
}

impl Incoming {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter();
        found
            .filter(|(one, _)| one.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
            .next()
    }

    pub fn headers_named(&self, name: &str) -> Vec<String> {
        let found = self.headers.iter();
        let found = found.filter(|(one, _)| one.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.clone()).collect()
    }

    pub fn query_pairs(&self) -> Vec<(String, String)> {
        self.query.as_deref().map(pairs).unwrap_or_default()
    }
}

/// Body trả về, gồm cả những cách cố ý trả sai.
#[derive(Debug)]
pub enum ReplyBody {
    Whole(Bytes),
    /// Từng phần một, tới khi đầu gửi đóng.
    Stream(mpsc::UnboundedReceiver<Bytes>),
    /// Hứa `total` byte, gửi `sent` rồi đóng.
    Cut {
        sent: Bytes,
        total: usize,
    },
    /// Đóng kết nối mà không trả gì.
    Close,
    /// Không bao giờ trả lời.
    Hang,
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: ReplyBody,
    pub delay: Duration,
    pub why: Why,
}

/// Vì sao có câu trả lời này.
#[derive(Debug, Default)]
pub struct Why {
    pub example: Option<ExampleRef>,
    pub score: Option<i32>,
    pub note: Option<String>,
    pub candidates: Vec<crate::examples::Candidate>,
    pub notes: Vec<String>,
}

/// Điều người chạy mock đang áp lên lời gọi.
#[derive(Default)]
pub struct Ask<'a> {
    pub scenario: Option<&'a MockScenario>,
    /// Status của lỗi giả.
    pub status: Option<u16>,
}

/// Một cách làm ra câu trả lời.
#[async_trait]
pub trait Answer: Send + Sync {
    async fn answer(&self, call: &Incoming, ask: &Ask<'_>) -> Reply;
}

/// Trả lời bằng ví dụ đã lưu.
pub struct Examples(pub Arc<Plan>);

#[async_trait]
impl Answer for Examples {
    async fn answer(&self, call: &Incoming, ask: &Ask<'_>) -> Reply {
        respond(&self.0, call, ask)
    }
}

fn json_reply(status: u16, value: &Value) -> Reply {
    Reply {
        status,
        headers: vec![(
            "Content-Type".into(),
            "application/json; charset=utf-8".into(),
        )],
        body: ReplyBody::Whole(value.to_string().into()),
        delay: Duration::ZERO,
        why: Why::default(),
    }
}

/// Lỗi do chính mock nói ra, cùng hình dạng để app đang thử đọc được.
pub(crate) fn error(status: u16, name: &str, message: &str) -> Reply {
    json_reply(
        status,
        &json!({"error": {"name": name, "message": message}}),
    )
}

fn respond(plan: &Plan, call: &Incoming, ask: &Ask<'_>) -> Reply {
    let search = choose(plan, call, ask.scenario);
    let mut reply = match search.found {
        Ok(found) => from_found(plan, call, ask.status, found),
        Err(message) => match ask.status {
            Some(status) => fault(status),
            None => {
                let nearest: Vec<Value> = search
                    .candidates
                    .iter()
                    .take(3)
                    .map(|one| {
                        json!({
                            "example": one.name,
                            "method": one.method,
                            "path": one.path,
                            "why": one.why.join(", "),
                        })
                    })
                    .collect();
                let body = json!({"error": {
                    "name": "mockRequestNotFoundError",
                    "message": message,
                    "nearest": nearest,
                }});
                let mut reply = json_reply(404, &body);
                reply.why.note = Some(match search.candidates.first() {
                    Some(one) if !one.why.is_empty() && !search.is_bare => {
                        let why = one.why.join(", ");
                        format!("gần nhất là {} {}, {why}", one.method, one.path)
                    }
                    _ => message,
                });
                reply
            }
        },
    };
    reply.why.candidates = search.candidates;
    reply
}

/// Câu trả lời khi lỗi giả không có ví dụ nào mang đúng status.
pub(crate) fn fault(status: u16) -> Reply {
    if !(200..=999).contains(&status) {
        let message = format!("lỗi giả ghi status {status} nên mock không trả được");
        return error(500, "mockFaultError", &message);
    }
    error(status, "mockFaultError", "mock cố ý trả lỗi này")
}

fn from_found(plan: &Plan, call: &Incoming, forced: Option<u16>, found: Found<'_>) -> Reply {
    let mut example = found.example;
    if let Some(status) = forced {
        match found
            .endpoint
            .examples
            .iter()
            .find(|one| one.status == status)
        {
            Some(own) => example = own,
            None => return fault(status),
        }
    }
    let template = Template {
        call,
        captured: &found.captured,
        variables: &plan.variables,
        notes: RefCell::default(),
    };
    let mut reply = from_example(example, call, &template);
    reply.why.example = Some(ExampleRef {
        request: found.endpoint.request.clone(),
        example: example.id.clone(),
        name: if example.name.is_empty() {
            found.endpoint.name.clone()
        } else {
            example.name.clone()
        },
    });
    reply.why.score = found.score;
    reply.why.note = found
        .pinned
        .then(|| "ví dụ được ghim trong kịch bản".to_owned());
    reply.why.notes.extend(template.notes.into_inner());
    reply
}

/// Những header nói về cách chở body lúc ghi lại, không còn đúng khi trả lại.
const DROPPED: [&str; 6] = [
    "content-length",
    "content-encoding",
    "transfer-encoding",
    "connection",
    "date",
    "keep-alive",
];

fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn guessed_type(example: &Example, is_text: bool) -> String {
    let kind = match example.language.as_str() {
        "json" => "application/json",
        "xml" => "application/xml",
        "html" => "text/html",
        _ if !is_text => return "application/octet-stream".into(),
        "text" => "text/plain",
        _ => match example.response_body.trim_ascii_start().first() {
            Some(b'{' | b'[') => "application/json",
            Some(b'<') => "text/html",
            _ => "text/plain",
        },
    };
    format!("{kind}; charset=utf-8")
}

/// Chữ lưu trong file luôn là UTF-8, dù server gốc nói bảng mã khác.
fn as_utf8(kind: &str) -> String {
    kind.split(';')
        .map(|part| {
            let is_charset = part.trim().to_ascii_lowercase().starts_with("charset=");
            if is_charset { " charset=utf-8" } else { part }
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub(crate) fn from_example(example: &Example, call: &Incoming, template: &Template<'_>) -> Reply {
    let mut notes = vec![];
    if example.status < 200 || example.status > 999 {
        let message = format!("ví dụ có status {} nên mock không trả được", example.status);
        return error(500, "mockExampleError", &message);
    }
    let is_text = std::str::from_utf8(&example.response_body).is_ok();
    let mut headers = vec![];
    for (name, value) in &example.response_headers {
        let lower = name.to_ascii_lowercase();
        if DROPPED.contains(&lower.as_str()) {
            continue;
        }
        let value = template.render(value);
        if !is_token(name) || value.chars().any(|c| c.is_control() && c != '\t') {
            notes.push(format!("bỏ header {name:?} vì viết sai"));
            continue;
        }
        let value = if lower == "content-type" && is_text {
            as_utf8(&value)
        } else {
            value
        };
        headers.push((name.clone(), value));
    }
    let has_type = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    let has_body = !example.response_body.is_empty();
    if !has_type && has_body {
        headers.push(("Content-Type".into(), guessed_type(example, is_text)));
    }
    let mut body = match std::str::from_utf8(&example.response_body) {
        Ok(text) => {
            let kind = headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
            let is_json =
                kind.is_some_and(|(_, value)| value.to_ascii_lowercase().contains("json"));
            Bytes::from(match is_json {
                true => template.render_json(text),
                false => template.render(text),
            })
        }
        Err(_) => example.response_body.clone(),
    };
    if matches!(example.status, 204 | 304) || call.method.eq_ignore_ascii_case("HEAD") {
        body = Bytes::new();
    }
    Reply {
        status: example.status,
        headers,
        body: ReplyBody::Whole(body),
        delay: Duration::ZERO,
        why: Why {
            notes,
            ..Why::default()
        },
    }
}

impl Reply {
    /// Áp cách kết thúc của lỗi giả lên câu trả lời đã có.
    pub(crate) fn ended(mut self, end: FaultEnd) -> Self {
        self.body = match (end, self.body) {
            (FaultEnd::Close, _) => ReplyBody::Close,
            (FaultEnd::Hang, _) => ReplyBody::Hang,
            (FaultEnd::Cut, ReplyBody::Whole(body)) => ReplyBody::Cut {
                sent: body.slice(..body.len() / 2),
                total: body.len().max(1),
            },
            (FaultEnd::Cut, other) => other,
        };
        self
    }
}
