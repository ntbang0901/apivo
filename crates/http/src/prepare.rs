//! Từ `Request` của người dùng tới danh sách header sẽ đi ra dây.

use s1post_core::{Headers, Request};

use crate::{HttpError, error::tagged};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Framing {
    None,
    Length,
    Chunked,
}

/// Header đã đủ để gửi, kèm cách gửi body tương ứng.
#[derive(Clone, Debug)]
pub(crate) struct Outgoing {
    pub headers: Headers,
    pub framing: Framing,
    pub expect_continue: bool,
    /// Sau khi trả lời xong, kết nối có dùng tiếp được không, xét theo phía request.
    pub keep_alive: bool,
}

pub(crate) fn validate(request: &Request) -> Result<(), HttpError> {
    let invalid = |reason: &str, code: &str| Err(HttpError::InvalidRequest(tagged(reason, code)));
    if !is_token(&request.method) {
        return invalid(
            "method chỉ được gồm chữ, số và dấu nối, không có dấu cách hay xuống dòng",
            "ERR_INVALID_HTTP_TOKEN",
        );
    }
    let url = &request.url;
    if !matches!(url.scheme.as_str(), "http" | "https" | "ws" | "wss") {
        let reason = format!("không hỗ trợ giao thức \"{}\"", url.scheme.escape_debug());
        return invalid(&reason, "ERR_INVALID_PROTOCOL");
    }
    if url.host.is_empty() {
        return invalid("URL thiếu tên miền", "ERR_INVALID_URL");
    }
    if url
        .host
        .bytes()
        .any(|b| b <= b' ' || b == 0x7f || b"/\\?#@".contains(&b))
    {
        return invalid(
            "tên miền trong URL có ký tự không hợp lệ",
            "ERR_INVALID_URL",
        );
    }
    if url.target().bytes().any(|b| b <= b' ' || b == 0x7f) {
        return invalid(
            "URL còn dấu cách, xuống dòng hoặc ký tự điều khiển chưa mã hóa",
            "ERR_UNESCAPED_CHARACTERS",
        );
    }
    for header in &request.headers {
        if !is_token(&header.name) {
            let reason = format!("tên header \"{}\" không hợp lệ", header.name.escape_debug());
            return invalid(&reason, "ERR_INVALID_HTTP_TOKEN");
        }
        // Không in giá trị ra: đây thường là token hoặc mật khẩu.
        if header.value.contains(['\r', '\n', '\0']) {
            let reason = format!("giá trị của header \"{}\" có ký tự xuống dòng", header.name);
            return invalid(&reason, "ERR_INVALID_CHAR");
        }
    }
    Ok(())
}

pub(crate) fn outgoing(request: &Request, chunked: bool, cookie: Option<String>) -> Outgoing {
    let mut headers = Headers::new();
    if !request.headers.contains("Host") {
        headers.push("Host", request.url.host_header());
    }
    for header in &request.headers {
        headers.push(&header.name, &header.value);
    }
    if let Some(cookie) = cookie
        && !headers.contains("Cookie")
    {
        headers.push("Cookie", cookie);
    }
    let body_len = request.body.len();
    let has_length = headers.contains("Content-Length");
    let framing = if has_token(&headers, "Transfer-Encoding", "chunked") {
        Framing::Chunked
    } else if has_length || headers.contains("Transfer-Encoding") {
        Framing::Length
    } else if body_len == 0 {
        if !is_bodyless(&request.method) {
            headers.push("Content-Length", "0");
        }
        Framing::None
    } else if chunked {
        headers.push("Transfer-Encoding", "chunked");
        Framing::Chunked
    } else {
        headers.push("Content-Length", body_len.to_string());
        Framing::Length
    };
    // Người dùng được phép ghi độ dài sai, hoặc không ghi, để thử server. Nhưng server sẽ hiểu
    // lệch request sau nếu dùng lại kết nối.
    let honest = match framing {
        Framing::Length => headers.get("Content-Length") == Some(&*body_len.to_string()),
        Framing::Chunked | Framing::None => !has_length,
    };
    Outgoing {
        expect_continue: body_len > 0 && has_token(&headers, "Expect", "100-continue"),
        keep_alive: honest && !has_token(&headers, "Connection", "close"),
        headers,
        framing,
    }
}

/// Header dạng danh sách (`a, b`) có chứa từ này không.
pub(crate) fn has_token(headers: &Headers, name: &str, token: &str) -> bool {
    headers
        .get_all(name)
        .flat_map(|value| value.split(','))
        .any(|item| item.trim().eq_ignore_ascii_case(token))
}

/// Làm hai lần cũng như một lần (RFC 9110 mục 9.2.2).
pub(crate) fn is_idempotent(method: &str) -> bool {
    matches!(
        method,
        "GET" | "HEAD" | "OPTIONS" | "TRACE" | "PUT" | "DELETE"
    )
}

/// Các method mà Postman không gửi `Content-Length: 0` khi thiếu body.
fn is_bodyless(method: &str) -> bool {
    matches!(
        method,
        "GET" | "HEAD" | "DELETE" | "OPTIONS" | "TRACE" | "CONNECT"
    )
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}
