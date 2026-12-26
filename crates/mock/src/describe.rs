//! Lời gọi và câu trả lời, viết lại cho nhật ký.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::{
    answer::{Incoming, Reply, ReplyBody},
    kept::{Bare, kept},
    log::{CallDetail, CallKind, CallRecord, Mask, Message, RawCall},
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

/// Phần body tới được tay người gọi.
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

/// Dòng nhật ký, đã che. Số thứ tự, kịch bản và thời gian do server điền.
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
    let at = SystemTime::now().duration_since(UNIX_EPOCH);
    CallRecord {
        at: at.map_or(0, |since| since.as_millis() as u64),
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
