//! Where the body of a response ends (RFC 9112 section 6.3).

use s1post_core::{Headers, HttpVersion};

use super::head::Head;
use crate::{HttpError, prepare::has_token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Length {
    None,
    Known(u64),
    Chunked,
    UntilClose,
}

pub(super) struct Framed {
    pub length: Length,
    pub keep_alive: bool,
}

pub(super) fn of(method: &str, head: &Head) -> Result<Framed, HttpError> {
    let headers = &head.headers;
    let switched = head.status == 101 || (method == "CONNECT" && head.status / 100 == 2);
    let length = if switched || method == "HEAD" || matches!(head.status, 204 | 304) {
        Length::None
    } else {
        body_length(headers)?
    };
    let persistent = match head.version {
        HttpVersion::Http10 => has_token(headers, "Connection", "keep-alive"),
        _ => !has_token(headers, "Connection", "close"),
    };
    // Having both a length and chunked means the two sides disagree, so the connection cannot be reused.
    let ambiguous = length == Length::Chunked && headers.contains("Content-Length");
    Ok(Framed {
        length,
        keep_alive: persistent && !switched && !ambiguous && length != Length::UntilClose,
    })
}

fn body_length(headers: &Headers) -> Result<Length, HttpError> {
    let mut codings = headers
        .get_all("Transfer-Encoding")
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|coding| !coding.is_empty() && !coding.eq_ignore_ascii_case("identity"))
        .peekable();
    if codings.peek().is_some() {
        let last = codings.last().unwrap_or_default();
        return Ok(if last.eq_ignore_ascii_case("chunked") {
            Length::Chunked
        } else {
            Length::UntilClose
        });
    }
    let mut length = None;
    for value in headers.get_all("Content-Length").flat_map(|v| v.split(',')) {
        let value = value.trim();
        if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad_length("Content-Length is not a number"));
        }
        let parsed: u64 = value
            .parse()
            .map_err(|_| bad_length("Content-Length is too large"))?;
        if length.is_some_and(|before| before != parsed) {
            return Err(HttpError::protocol(
                "there are several different Content-Length values",
                "HPE_UNEXPECTED_CONTENT_LENGTH",
            ));
        }
        length = Some(parsed);
    }
    Ok(length.map_or(Length::UntilClose, Length::Known))
}

fn bad_length(reason: &str) -> HttpError {
    HttpError::protocol(reason, "HPE_INVALID_CONTENT_LENGTH")
}
