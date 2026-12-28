//! From one call to one answer.

use std::{cell::RefCell, sync::Arc, time::Duration};

use async_trait::async_trait;
use bytes::Bytes;
use s1post_store::{FaultEnd, MockScenario};
use serde_json::{Value, json};

use crate::{
    examples::{Example, Found, body::pairs, choose},
    log::ExampleRef,
    plan::Plan,
    stream::Parts,
    template::Template,
};

/// A call received in full.
#[derive(Clone, Debug, Default)]
pub struct Incoming {
    pub method: String,
    /// Starts with `/`, still percent-encoded.
    pub path: String,
    pub query: Option<String>,
    /// Lowercase name.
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

/// The body returned, including the deliberately wrong ways.
#[derive(Debug)]
pub enum ReplyBody {
    Whole(Bytes),
    /// Piece by piece, until the sending end closes.
    Stream(Parts),
    /// Promises `total` bytes, sends `sent` and closes.
    Cut {
        sent: Bytes,
        total: usize,
    },
    /// Closes the connection without answering.
    Close,
    /// Never answers.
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

/// Why this answer was given.
#[derive(Debug, Default)]
pub struct Why {
    pub example: Option<ExampleRef>,
    pub score: Option<i32>,
    pub note: Option<String>,
    pub candidates: Vec<crate::examples::Candidate>,
    pub notes: Vec<String>,
}

/// What the person running the mock is applying to calls.
#[derive(Default)]
pub struct Ask<'a> {
    pub scenario: Option<&'a MockScenario>,
    /// The status of the fault.
    pub status: Option<u16>,
}

/// One way of producing an answer.
#[async_trait]
pub trait Answer: Send + Sync {
    async fn answer(&self, call: &Incoming, ask: &Ask<'_>) -> Reply;
}

/// Answer with a saved example.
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

/// The mock's own errors, in one shape so the app under test can read them.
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
                        format!("closest is {} {}, {why}", one.method, one.path)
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

/// The answer when a fault has no example with that status.
pub(crate) fn fault(status: u16) -> Reply {
    if !(200..=999).contains(&status) {
        let message = format!("the fault asks for status {status}, which the mock cannot return");
        return error(500, "mockFaultError", &message);
    }
    error(
        status,
        "mockFaultError",
        "the mock returned this error on purpose",
    )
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
        .then(|| "the example is pinned in the scenario".to_owned());
    reply.why.notes.extend(template.notes.into_inner());
    reply
}

/// Headers describing how the body was carried when recorded, no longer true when replayed.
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

/// Text stored in the file is always UTF-8, even if the original server declared another charset.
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
        let message = format!(
            "the example has status {}, which the mock cannot return",
            example.status
        );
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
            notes.push(format!(
                "dropped the header {name:?} because it is malformed"
            ));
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
    /// Applies the way a fault ends to the existing answer.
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
