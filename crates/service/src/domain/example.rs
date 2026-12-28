//! Examples: keep a response next to its request, view it again, and compare responses.

mod compare;
mod make;

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_inspect::charset::{decode, detect, encode};
use s1post_local::now;
use s1post_runner::{decode_base64, reason_phrase};
use s1post_store::{ExampleDoc, new_id};
use serde::Deserialize;
use ts_rs::TS;

use super::{
    request::report::{Pair, ResponseView, SendReport},
    response::{StoredResponse, kind::ContentKind},
};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("example.make", make::make),
        Route::new("example.show", show),
        Route::new("example.compare", compare::compare),
    ]
}

/// Response content: readable text, or bytes.
enum Content {
    Text(String),
    Bytes(Vec<u8>),
}

impl Content {
    fn read(content_type: &str, kind: ContentKind, body: &[u8]) -> Self {
        let readable = kind.is_text() && kind != ContentKind::MsgPack;
        let (charset, _) = detect(content_type, body);
        match decode(body, charset) {
            Some(decoded) if readable && !decoded.broken => Self::Text(decoded.text),
            _ => Self::Bytes(body.to_vec()),
        }
    }

    fn of(example: &ExampleDoc) -> Self {
        let body = &example.response.body;
        match decode_base64(body).filter(|_| example.response.base64) {
            Some(bytes) => Self::Bytes(bytes),
            None => Self::Text(body.clone()),
        }
    }

    fn size(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Bytes(bytes) => bytes.len(),
        }
    }
}

fn to_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn content_type(headers: &[Pair]) -> &str {
    let found = headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case("content-type"));
    found.map_or("", |header| &header.value)
}

/// The example's enabled headers.
fn headers(example: &ExampleDoc) -> Vec<Pair> {
    let enabled = example
        .response
        .headers
        .iter()
        .filter(|field| field.enabled);
    enabled
        .map(|field| Pair {
            name: field.name.clone(),
            value: field.value.clone().unwrap_or_default(),
            secret: false,
        })
        .collect()
}

#[derive(Deserialize, TS)]
struct ShowExample {
    example: ExampleDoc,
}

/// Puts the example's response in memory, to view it like one just received.
async fn show(ctx: Ctx, params: ShowExample) -> Result<SendReport, ApiError> {
    let ShowExample { example } = params;
    let headers = headers(&example);
    let declared = content_type(&headers);
    let bytes = match Content::of(&example) {
        // The example keeps text, while its headers may still declare the server's old charset.
        Content::Text(text) => encode(&text, declared),
        Content::Bytes(bytes) => bytes,
    };
    let mime = match (declared, example.response.language.as_str()) {
        ("", "json") => "application/json",
        ("", "xml") => "application/xml",
        ("", "html") => "text/html",
        (declared, _) => declared.split(';').next().unwrap_or_default().trim(),
    };
    let mime = mime.to_ascii_lowercase();
    let kind = ContentKind::guess(&mime, &bytes);
    let status = example.response.status;
    let id = new_id();
    let response = ResponseView {
        status,
        reason: match example.response.reason {
            reason if reason.is_empty() => reason_phrase(status).into(),
            reason => reason,
        },
        headers,
        mime: mime.clone(),
        language: kind,
        size: bytes.len() as u64,
        ..ResponseView::default()
    };
    let stored = StoredResponse {
        mime,
        kind,
        body: bytes.into(),
        ..StoredResponse::default()
    };
    ctx.app.responses().put(&id, stored);
    Ok(SendReport {
        id,
        at: now(),
        response: Some(response),
        ..SendReport::default()
    })
}
