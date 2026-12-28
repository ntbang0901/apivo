//! The record of one stream: what went through it and how the call ended.

use std::collections::{BTreeSet, VecDeque};

use s1post_core::Headers;
use s1post_grpc::{json, status};
use s1post_http::HttpError;

use crate::{view::ClosedBy, wire};

/// The result body keeps at most this many messages and bytes, dropping the oldest.
const KEPT_MESSAGES: usize = 1000;
const KEPT_BYTES: usize = 50 << 20;

/// What has gone through the stream so far. Readable even when the call is cancelled midway.
#[derive(Default)]
pub struct Record {
    pub sent: u32,
    pub sent_bytes: u64,
    pub received: u32,
    pub received_bytes: u64,
    pub kept: VecDeque<String>,
    kept_bytes: usize,
    pub dropped: u32,
    /// Field numbers the server sent that the definitions do not have.
    pub unknown: BTreeSet<u32>,
    /// Number of received messages that did not match the definitions.
    pub undecoded: u32,
    pub headers: Headers,
    pub first_byte: Option<std::time::Duration>,
}

impl Record {
    /// Records one received message; `size` is its number of bytes on the wire.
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

/// How the call ended.
pub struct End {
    pub code: u32,
    pub message: String,
    pub details: Vec<u8>,
    pub trailers: Headers,
    pub by: ClosedBy,
    /// The connection failed at the TLS layer: the call counts as not reaching the server.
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

/// Splits the status from the metadata when the server sends them in one set of headers.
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
            "the server finished without sending a status",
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
