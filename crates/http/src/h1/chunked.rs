use bytes::{Buf, Bytes, BytesMut};
use httparse::{EMPTY_HEADER, Error as Bad, Status};
use s1post_core::Headers;

use super::head::{collect, describe, find_end, mask, require_crlf};
use crate::HttpError;

/// Dòng ghi kích thước có thể kèm phần mở rộng, nhưng dài hơn mức này là có chuyện.
const MAX_LINE: usize = 16 * 1024;
const MAX_TRAILERS: usize = 1024 * 1024;

pub(super) enum Step {
    Data(Bytes),
    NeedMore,
    Done(Headers),
}

enum State {
    Size,
    Data(u64),
    DataEnd,
    Trailers,
}

pub(super) struct Chunked {
    state: State,
    lenient: bool,
}

impl Chunked {
    pub fn new(lenient: bool) -> Self {
        Self {
            state: State::Size,
            lenient,
        }
    }

    pub fn next(&mut self, buf: &mut BytesMut) -> Result<Step, HttpError> {
        loop {
            match self.state {
                State::Size => {
                    let Some(line) = self.line(buf)? else {
                        return Ok(Step::NeedMore);
                    };
                    self.state = match size(&line)? {
                        0 => State::Trailers,
                        size => State::Data(size),
                    };
                }
                State::Data(left) => {
                    if buf.is_empty() {
                        return Ok(Step::NeedMore);
                    }
                    let take = left.min(buf.len() as u64);
                    self.state = match left - take {
                        0 => State::DataEnd,
                        left => State::Data(left),
                    };
                    return Ok(Step::Data(buf.split_to(take as usize).freeze()));
                }
                State::DataEnd => {
                    let misplaced = match buf[..] {
                        [] => return Ok(Step::NeedMore),
                        [b'\n', ..] => false,
                        [b'\r', ref rest @ ..] => rest.first().is_some_and(|b| *b != b'\n'),
                        _ => true,
                    };
                    if misplaced {
                        return Err(HttpError::protocol(
                            "đoạn dữ liệu dài hơn kích thước đã ghi",
                            "HPE_INVALID_CHUNK_SIZE",
                        ));
                    }
                    if self.line(buf)?.is_none() {
                        return Ok(Step::NeedMore);
                    }
                    self.state = State::Size;
                }
                State::Trailers => return self.trailers(buf),
            }
        }
    }

    fn line(&self, buf: &mut BytesMut) -> Result<Option<Bytes>, HttpError> {
        match buf.iter().position(|b| *b == b'\n') {
            Some(end) if end <= MAX_LINE => {
                let line = buf.split_to(end + 1).freeze();
                if !self.lenient && !line.ends_with(b"\r\n") {
                    require_crlf(&[b"x", &line[..]].concat())?;
                }
                Ok(Some(line))
            }
            None if buf.len() <= MAX_LINE => Ok(None),
            _ => Err(HttpError::protocol(
                "dòng ghi kích thước đoạn quá dài",
                "HPE_INVALID_CHUNK_SIZE",
            )),
        }
    }

    fn trailers(&self, buf: &mut BytesMut) -> Result<Step, HttpError> {
        let empty = match buf[..] {
            [] | [b'\r'] => return Ok(Step::NeedMore),
            [b'\r', b'\n', ..] => 2,
            [b'\n', ..] if self.lenient => 1,
            _ => 0,
        };
        if empty > 0 {
            buf.advance(empty);
            return Ok(Step::Done(Headers::new()));
        }
        let Some(end) = find_end(buf, 0) else {
            if buf.len() > MAX_TRAILERS {
                return Err(HttpError::HeadersTooLarge {
                    limit: MAX_TRAILERS,
                });
            }
            return Ok(Step::NeedMore);
        };
        let raw = buf.split_to(end);
        if !self.lenient {
            require_crlf(&raw)?;
        }
        let masked = mask(&raw, self.lenient);
        let mut slots = vec![EMPTY_HEADER; 32];
        loop {
            match httparse::parse_headers(&masked, &mut slots) {
                Ok(Status::Complete((_, parsed))) => {
                    return Ok(Step::Done(collect(parsed, &masked, &raw)));
                }
                Ok(Status::Partial) => return Err(HttpError::Closed),
                Err(Bad::TooManyHeaders) => {
                    let more = slots.len() * 4;
                    slots = vec![EMPTY_HEADER; more];
                }
                Err(error) => return Err(describe(error)),
            }
        }
    }
}

fn size(line: &[u8]) -> Result<u64, HttpError> {
    let digits = line.split(|b| *b == b';').next().unwrap_or_default();
    let digits = digits.trim_ascii();
    let valid = !digits.is_empty() && digits.iter().all(u8::is_ascii_hexdigit);
    std::str::from_utf8(digits)
        .ok()
        .filter(|_| valid)
        .and_then(|digits| u64::from_str_radix(digits, 16).ok())
        .ok_or_else(|| {
            HttpError::protocol("kích thước đoạn không hợp lệ", "HPE_INVALID_CHUNK_SIZE")
        })
}
