//! Đọc dòng trạng thái và header của response HTTP/1.x.

use std::borrow::Cow;

use bytes::{Buf, BytesMut};
use httparse::{EMPTY_HEADER, Error as Bad, ParserConfig, Status};
use s1post_core::{Headers, HttpVersion};

use crate::HttpError;

/// Khi người dùng không đặt giới hạn: đủ lớn cho mọi server thật, mà vẫn chặn được luồng
/// header không bao giờ dứt.
const DEFAULT_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Debug)]
pub(crate) struct Head {
    pub version: HttpVersion,
    pub status: u16,
    pub reason: String,
    pub headers: Headers,
    /// Số byte trên dây, gồm cả dòng trống cuối.
    pub len: usize,
}

pub(crate) struct HeadReader {
    lenient: bool,
    limit: Option<usize>,
    /// Đã tìm dòng trống tới đây, để khỏi quét lại từ đầu mỗi khi có thêm vài byte.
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

    /// Lấy phần đầu ra khỏi `buf`. `None` khi chưa về đủ.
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

/// Báo ngay khi phía kia không nói HTTP, vì server như vậy thường im lặng chờ và ta sẽ đợi mãi.
fn check_greeting(buf: &[u8]) -> Result<(), HttpError> {
    let start = &buf[blank_lines(buf)..];
    if start.iter().zip(b"HTTP/").all(|(got, want)| got == want) {
        return Ok(());
    }
    let reason = match start {
        [0x15 | 0x16, 3, ..] => "cổng này dùng TLS, hãy thử lại với https://",
        [0x15 | 0x16] => return Ok(()),
        [0, 0, _, 4, ..] => {
            "cổng này chỉ nói HTTP/2 không mã hóa, muốn gửi thì phải ép dùng HTTP/2 (--http 2)"
        }
        [0, ..] if start.len() < 4 => return Ok(()),
        _ => "phía kia không nói HTTP",
    };
    Err(HttpError::protocol(reason, "HPE_INVALID_CONSTANT"))
}

/// Server cũ hay gửi thừa dòng trống sau response trước đó.
fn blank_lines(buf: &[u8]) -> usize {
    buf.iter()
        .position(|b| !matches!(b, b'\r' | b'\n'))
        .unwrap_or(buf.len())
}

/// Vị trí ngay sau dòng trống kết thúc header.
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

/// httparse bỏ phần chữ khi có ký tự ngoài ASCII, nên phải tự lấy.
fn reason(raw: &[u8]) -> String {
    let start = &raw[blank_lines(raw)..];
    let line = start.split(|b| *b == b'\n').next().unwrap_or_default();
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let mut words = line.splitn(2, |b| *b == b' ');
    let rest = words.nth(1).unwrap_or_default().trim_ascii_start();
    text(rest.get(3..).unwrap_or_default().trim_ascii())
}

/// httparse luôn từ chối ký tự điều khiển trong giá trị header. Khi được phép nới lỏng thì đưa cho nó
/// bản đã thay bằng byte nó nhận, rồi `collect` lấy lại byte thật theo vị trí.
pub(super) fn mask(raw: &[u8], lenient: bool) -> Cow<'_, [u8]> {
    let is_control = |b: &u8| b.is_ascii_control() && !matches!(b, b'\t' | b'\r' | b'\n' | 0);
    if !lenient || !raw.iter().any(is_control) {
        return raw.into();
    }
    let swap = |b: &u8| if is_control(b) { 0x80 } else { *b };
    raw.iter().map(swap).collect()
}

/// `parsed` trỏ vào `masked`, bản cùng độ dài với `raw`.
pub(super) fn collect(parsed: &[httparse::Header<'_>], masked: &[u8], raw: &[u8]) -> Headers {
    let mut headers = Headers::new();
    for header in parsed {
        let at = (header.value.as_ptr() as usize).wrapping_sub(masked.as_ptr() as usize);
        let value = raw.get(at..at.saturating_add(header.value.len()));
        headers.push(header.name, unfold(text(value.unwrap_or(header.value))));
    }
    headers
}

/// Header nhiều dòng kiểu cũ: mỗi chỗ xuống dòng thay bằng một dấu cách (RFC 9112 mục 5.2).
fn unfold(value: String) -> String {
    if !value.contains('\n') {
        return value;
    }
    let lines: Vec<_> = value.split('\n').map(str::trim).collect();
    lines.join(" ")
}

/// UTF-8 nếu đọc được, không thì latin-1 như HTTP đời đầu.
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
                "dòng kết thúc bằng LF thay vì CRLF; bật chế độ chấp nhận response sai chuẩn để đọc",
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
            "tên header trong response có ký tự không hợp lệ",
            "HPE_INVALID_HEADER_TOKEN",
        ),
        Bad::HeaderValue => (
            "giá trị header trong response có ký tự không hợp lệ",
            "HPE_INVALID_HEADER_TOKEN",
        ),
        Bad::NewLine => ("xuống dòng sai chỗ trong header", "HPE_CR_EXPECTED"),
        Bad::Status => (
            "mã trạng thái không phải là số có ba chữ số",
            "HPE_INVALID_STATUS",
        ),
        Bad::Version => ("phiên bản HTTP lạ", "HPE_INVALID_CONSTANT"),
        _ => ("dòng trạng thái không hợp lệ", "HPE_INVALID_CONSTANT"),
    };
    HttpError::protocol(reason, code)
}
