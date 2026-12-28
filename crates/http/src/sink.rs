use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use s1post_core::Headers;

use crate::{
    HttpError, Observer, Progress,
    decode::{DecodeFail, Decoder},
};

/// Slack for compressed data larger than the original, common with small bodies.
const RAW_SLACK: u64 = 64 * 1024;

/// Where the body goes: decompressed, checked against the limit, shown to the observer, then kept.
pub(crate) struct BodySink {
    decoder: Option<Decoder>,
    /// The bytes on the wire, kept in case decompression fails. Empty when the body is not compressed.
    raw: BytesMut,
    body: BytesMut,
    received: u64,
    limit: Option<u64>,
    observer: Option<Arc<dyn Observer>>,
    decode_error: Option<String>,
    warning: Option<String>,
}

pub(crate) struct Outcome {
    pub body: Bytes,
    pub received: u64,
    pub decode_error: Option<String>,
    pub warning: Option<String>,
}

/// Compressed data is almost never readable text. A body like that means the server declared compression
/// and forgot to apply it, and some formats can still "decompress" it into garbage.
fn is_text(raw: &[u8]) -> bool {
    std::str::from_utf8(raw).is_ok_and(|text| {
        let mut characters = text.chars();
        characters.all(|c| !c.is_control() || matches!(c, '\t' | '\r' | '\n'))
    })
}

impl BodySink {
    pub fn new(headers: &Headers, limit: Option<u64>, observer: Option<Arc<dyn Observer>>) -> Self {
        let (decoder, decode_error) = match Decoder::for_headers(headers) {
            Ok(decoder) => (decoder, None),
            Err(reason) => (None, Some(reason)),
        };
        Self {
            decoder,
            raw: BytesMut::new(),
            body: BytesMut::new(),
            received: 0,
            limit,
            observer,
            decode_error,
            warning: None,
        }
    }

    pub fn push(&mut self, data: &[u8]) -> Result<(), HttpError> {
        self.received += data.len() as u64;
        let Some(mut decoder) = self.decoder.take() else {
            return self.accept(data);
        };
        self.raw.extend_from_slice(data);
        if let Some(limit) = self.limit
            && self.raw.len() as u64 > limit.saturating_add(RAW_SLACK)
        {
            return Err(HttpError::BodyTooLarge { limit });
        }
        match decoder.push(data, &mut |piece| self.accept(piece)) {
            Ok(()) => {
                self.decoder = Some(decoder);
                Ok(())
            }
            Err(DecodeFail::Stopped(error)) => Err(error),
            Err(DecodeFail::Corrupt(reason)) => self.fall_back_to_raw(reason),
        }
    }

    /// End of body: check that the compressed data is complete.
    ///
    /// Some servers push the data out and never write the trailer. The text decompressed so far is still
    /// right, so it is kept, as browsers and Postman do.
    pub fn end(&mut self) -> Result<(), HttpError> {
        match self.decoder.take().map(|decoder| decoder.finish()) {
            Some(Err(reason)) if self.body.is_empty() || is_text(&self.raw) => {
                self.fall_back_to_raw(reason)
            }
            Some(Err(reason)) => {
                self.warning = Some(format!(
                    "{reason}; kept only the part that could be decompressed"
                ));
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Number of bytes received on the wire.
    pub fn received(&self) -> u64 {
        self.received
    }

    pub fn finish(self) -> Outcome {
        Outcome {
            body: self.body.freeze(),
            received: self.received,
            decode_error: self.decode_error,
            warning: self.warning,
        }
    }

    fn accept(&mut self, data: &[u8]) -> Result<(), HttpError> {
        if let Some(limit) = self.limit
            && self.body.len() as u64 + data.len() as u64 > limit
        {
            return Err(HttpError::BodyTooLarge { limit });
        }
        self.body.extend_from_slice(data);
        if let Some(observer) = &self.observer {
            observer.on_progress(Progress::Chunk(Bytes::copy_from_slice(data)));
        }
        Ok(())
    }

    fn fall_back_to_raw(&mut self, reason: String) -> Result<(), HttpError> {
        self.decode_error = Some(reason);
        let seen = !std::mem::take(&mut self.body).is_empty();
        let raw = std::mem::take(&mut self.raw);
        if seen {
            // The observer already showed part of the decompressed text; mixing raw bytes in only confuses.
            self.observer = None;
        }
        self.accept(&raw)
    }
}
