//! The call and the answer, rewritten for the log.

use crate::{
    answer::{Incoming, Reply, ReplyBody},
    kept::{Bare, kept},
    log::{CallDetail, CallKind, CallRecord, Mask, Message, RawCall},
    record::now_ms,
};

fn message(mask: &dyn Mask, headers: &[(String, String)], body: &[u8]) -> Message {
    let headers = headers
        .iter()
        .map(|(name, value)| (name.clone(), mask.field(name, value)))
        .collect();
    let kept = kept(mask, body);
    Message {
        headers,
        body: kept.text,
        base64: kept.base64,
        cut: kept.cut,
    }
}

/// The part of the body that reached the caller.
fn sent(reply: &Reply) -> &[u8] {
    match &reply.body {
        ReplyBody::Whole(bytes) => bytes,
        ReplyBody::Cut { sent, .. } => sent,
        ReplyBody::Stream(_) | ReplyBody::Close | ReplyBody::Hang => &[],
    }
}

fn path_of(call: &Incoming) -> String {
    match &call.query {
        Some(query) => format!("{}?{query}", call.path),
        None => call.path.clone(),
    }
}

pub(crate) fn raw(call: &Incoming, reply: &Reply) -> RawCall {
    RawCall {
        path: path_of(call),
        request: message(&Bare, &call.headers, &call.body),
        response: message(&Bare, &reply.headers, sent(reply)),
    }
}

/// One log line, masked. The server fills in the sequence number, scenario and time.
pub(crate) fn describe(
    mask: &dyn Mask,
    call: &Incoming,
    reply: &Reply,
    kind: CallKind,
) -> CallRecord {
    let answered = !matches!(reply.body, ReplyBody::Close | ReplyBody::Hang);
    let why = &reply.why;
    let mut candidates = why.candidates.clone();
    for one in &mut candidates {
        for text in &mut one.why {
            *text = mask.body(text);
        }
    }
    CallRecord {
        at: now_ms(),
        kind,
        method: call.method.clone(),
        path: mask.url(&path_of(call)),
        status: if answered { reply.status } else { 0 },
        example: why.example.clone(),
        note: why.note.as_deref().map(|note| mask.body(note)),
        score: why.score,
        detail: Some(CallDetail {
            request: message(mask, &call.headers, &call.body),
            response: message(mask, &reply.headers, sent(reply)),
            candidates,
            notes: why.notes.iter().map(|note| mask.body(note)).collect(),
        }),
        ..CallRecord::default()
    }
}
