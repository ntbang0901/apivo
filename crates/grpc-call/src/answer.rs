//! Turns what went over the stream into the result of the call.

use std::time::Duration;

use bytes::Bytes;
use s1post_core::Headers;
use s1post_grpc::{MethodKind, Schema, status};

use crate::{
    record::{End, Record},
    view::{ClosedBy, Detail, Hint, Outcome},
    wire,
};

/// The last line of the stream.
pub fn closing(ended: &End, deadline: Option<Duration>) -> String {
    match ended.by {
        ClosedBy::Server => format!("Server closed: {} {}", ended.code, status::name(ended.code)),
        ClosedBy::You => "You canceled the call".into(),
        ClosedBy::Deadline => {
            let millis = deadline.unwrap_or_default().as_millis();
            format!("Deadline of {millis} ms passed; the stream was closed")
        }
        ClosedBy::Network => format!("Connection lost: {}", ended.message),
        ClosedBy::App => format!("The app closed the stream: {}", ended.message),
    }
}

/// What the user should know about the received messages.
pub fn notes(record: &Record) -> Vec<String> {
    let mut notes = vec![];
    if !record.unknown.is_empty() {
        let numbers: Vec<_> = record.unknown.iter().map(u32::to_string).collect();
        notes.push(format!(
            "the server sent data that is not in the definitions (field number: {}); try reloading the definitions",
            numbers.join(", ")
        ));
    }
    if record.undecoded > 0 {
        let what = match record.undecoded {
            1 => "1 message does not match the definitions and is".to_owned(),
            count => format!("{count} messages do not match the definitions and are"),
        };
        notes.push(format!(
            "{what} shown as raw bytes; try reloading the definitions"
        ));
    }
    notes
}

/// When the server returns one message the body is that message; for a stream the body is an array of the kept messages.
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
