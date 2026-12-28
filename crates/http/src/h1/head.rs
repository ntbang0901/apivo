//! Reads the status line and headers of an HTTP/1.x response.

use std::borrow::Cow;

use bytes::{Buf, BytesMut};
use httparse::{EMPTY_HEADER, Error as Bad, ParserConfig, Status};
use s1post_core::{Headers, HttpVersion};

use crate::HttpError;

/// Used when the user sets no limit: large enough for any real server, and still stops a header stream
/// that never ends.
const DEFAULT_LIMIT: usize = 8_000_000;

#[derive(Debug)]
pub(crate) struct Head {
    pub version: HttpVersion,
    pub status: u16,
    pub reason: String,
    pub headers: Headers,
    /// Number of bytes on the wire, including the final blank line.
    pub len: usize,
}

pub(crate) struct HeadReader {
    lenient: bool,
    limit: Option<usize>,
    /// The blank line has been searched up to here, so a few more bytes do not rescan from the start.
    scanned: usize,
}

impl HeadReader {
    pub fn new(lenient: bool, limit: Option<usize>) -> Self {
        Self {
            lenient,
            limit,
            scanned: 0,
        }
    }

    /// Takes the head out of `buf`. `None` until it has fully arrived.
    pub fn next(&mut self, buf: &mut BytesMut) -> Result<Option<Head>, HttpError> {
        let limit = self.limit.unwrap_or(DEFAULT_LIMIT);
        if self.scanned == 0 {
            check_greeting(buf)?;
        }
        let Some(end) = find_end(buf, self.scanned) else {
            if buf.len() > limit {
                return Err(HttpError::HeadersTooLarge { limit });
            }
            self.scanned = buf.len().saturating_sub(3);
            return Ok(None);
        };
        if end > limit {
            return Err(HttpError::HeadersTooLarge { limit });
        }
        self.scanned = 0;
        let head = parse(&buf[..end], self.lenient)?;
        buf.advance(end);
        Ok(Some(head))
    }
}

/// Fails at once when the other side does not speak HTTP, because such a server often just waits silently.
fn check_greeting(buf: &[u8]) -> Result<(), HttpError> {
    let start = &buf[blank_lines(buf)..];
    if start.iter().zip(b"HTTP/").all(|(got, want)| got == want) {
        return Ok(());
    }
    let reason = match start {
        [0x15 | 0x16, 3, ..] => "this port uses TLS; try https://",
        [0x15 | 0x16] => return Ok(()),
        [0, 0, _, 4, ..] => {
            "this port only speaks unencrypted HTTP/2; force HTTP/2 to send to it (--http 2)"
        }
        [0, ..] if start.len() < 4 => return Ok(()),
        _ => "the other side does not speak HTTP",
    };
    Err(HttpError::protocol(reason, "HPE_INVALID_CONSTANT"))
}

/// Old servers often send an extra blank line after the previous response.
fn blank_lines(buf: &[u8]) -> usize {
    buf.iter()
        .position(|b| !matches!(b, b'\r' | b'\n'))
        .unwrap_or(buf.len())
}

/// The position right after the blank line that ends the headers.
pub(super) fn find_end(buf: &[u8], from: usize) -> Option<usize> {
    let from = from.max(blank_lines(buf));
    let rest = buf.get(from..)?;
    let mut lines = rest.iter().enumerate().filter(|(_, b)| **b == b'\n');
    lines.find_map(|(at, _)| match rest[at + 1..] {
        [b'\n', ..] => Some(from + at + 2),
        [b'\r', b'\n', ..] => Some(from + at + 3),
        _ => None,
    })
}

fn parse(raw: &[u8], lenient: bool) -> Result<Head, HttpError> {
    let mut config = ParserConfig::default();
    if lenient {
        config.allow_spaces_after_header_name_in_responses(true);
        config.allow_obsolete_multiline_headers_in_responses(true);
        config.allow_multiple_spaces_in_response_status_delimiters(true);
    } else {
        require_crlf(raw)?;
    }
    let masked = mask(raw, lenient);
    let mut slots = vec![EMPTY_HEADER; 64];
    loop {
        let mut response = httparse::Response::new(&mut slots);
        match config.parse_response(&mut response, &masked) {
            Ok(Status::Complete(_)) => {
                let version = match response.version {
                    Some(0) => HttpVersion::Http10,
                    _ => HttpVersion::Http11,
                };
                return Ok(Head {
                    version,
                    status: response.code.unwrap_or_default(),
                    reason: reason(raw),
                    headers: collect(response.headers, &masked, raw),
                    len: raw.len(),
                });
            }
            Err(Bad::TooManyHeaders) => {
                let more = slots.len() * 4;
                slots = vec![EMPTY_HEADER; more];
            }
            Ok(Status::Partial) => return Err(HttpError::Closed),
            Err(error) => return Err(describe(error)),
        }
    }
}

/// httparse drops the reason phrase when it has non-ASCII characters, so it is read here.
fn reason(raw: &[u8]) -> String {
    let start = &raw[blank_lines(raw)..];
    let line = start.split(|b| *b == b'\n').next().unwrap_or_default();
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let mut words = line.splitn(2, |b| *b == b' ');
    let rest = words.nth(1).unwrap_or_default().trim_ascii_start();
    text(rest.get(3..).unwrap_or_default().trim_ascii())
}

/// httparse always rejects control characters in header values. When leniency is allowed, it gets a copy
/// with them replaced by a byte it accepts, and `collect` takes the real bytes back by position.
pub(super) fn mask(raw: &[u8], lenient: bool) -> Cow<'_, [u8]> {
    let is_control = |b: &u8| b.is_ascii_control() && !matches!(b, b'\t' | b'\r' | b'\n' | 0);
    if !lenient || !raw.iter().any(is_control) {
        return raw.into();
    }
    let swap = |b: &u8| if is_control(b) { 0x80 } else { *b };
    raw.iter().map(swap).collect()
}

/// `parsed` points into `masked`, which has the same length as `raw`.
pub(super) fn collect(parsed: &[httparse::Header<'_>], masked: &[u8], raw: &[u8]) -> Headers {
    let mut headers = Headers::new();
    for header in parsed {
        let at = (header.value.as_ptr() as usize).wrapping_sub(masked.as_ptr() as usize);
        let value = raw.get(at..at.saturating_add(header.value.len()));
        headers.push(header.name, unfold(text(value.unwrap_or(header.value))));
    }
    headers
}

/// Old-style folded headers: each line break becomes one space (RFC 9112 section 5.2).
fn unfold(value: String) -> String {
    if !value.contains('\n') {
        return value;
    }
    let lines: Vec<_> = value.split('\n').map(str::trim).collect();
    lines.join(" ")
}

/// UTF-8 when it decodes, otherwise latin-1 as early HTTP did.
pub(crate) fn text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|b| *b as char).collect(),
    }
}

pub(super) fn require_crlf(raw: &[u8]) -> Result<(), HttpError> {
    let mut previous = b'\r';
    for &byte in &raw[blank_lines(raw)..] {
        if byte == b'\n' && previous != b'\r' {
            return Err(HttpError::protocol(
                "a line ends with LF instead of CRLF; allow non-standard responses to read it",
                "HPE_CR_EXPECTED",
            ));
        }
        previous = byte;
    }
    Ok(())
}

pub(super) fn describe(error: Bad) -> HttpError {
    let (reason, code) = match error {
        Bad::HeaderName => (
            "a header name in the response has invalid characters",
            "HPE_INVALID_HEADER_TOKEN",
        ),
        Bad::HeaderValue => (
            "a header value in the response has invalid characters",
            "HPE_INVALID_HEADER_TOKEN",
        ),
        Bad::NewLine => ("misplaced line break in the headers", "HPE_CR_EXPECTED"),
        Bad::Status => (
            "the status code is not a three-digit number",
            "HPE_INVALID_STATUS",
        ),
        Bad::Version => ("unknown HTTP version", "HPE_INVALID_CONSTANT"),
        _ => ("invalid status line", "HPE_INVALID_CONSTANT"),
    };
    HttpError::protocol(reason, code)
}
