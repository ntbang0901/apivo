//! Từ `Request` của người dùng tới danh sách header sẽ đi ra dây.

use s1post_core::{Header, Headers, Request};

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
    let stored = cookie.map_or_else(String::new, |stored| untyped(&request.headers, &stored));
    let is_cookie = |header: &Header| header.name.eq_ignore_ascii_case("Cookie");
    let last_typed = request.headers.iter().rposition(is_cookie);
    for (at, header) in request.headers.iter().enumerate() {
        if Some(at) == last_typed && !stored.is_empty() {
            let typed = header.value.trim_end_matches([';', ' ']);
            let separator = if typed.is_empty() { "" } else { "; " };
            headers.push(&header.name, format!("{typed}{separator}{stored}"));
        } else {
            headers.push(&header.name, &header.value);
        }
    }
    if last_typed.is_none() && !stored.is_empty() {
        headers.push("Cookie", stored);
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

/// Cookie trong kho, bỏ những cái trùng tên với cookie người dùng đã gõ. Postman gửi cả hai, nhưng gõ lại
/// một cookie thường là để thay nó.
fn untyped(headers: &Headers, stored: &str) -> String {
    let name = |cookie: &str| Some(cookie.split_once('=')?.0.trim().to_owned());
    let typed: Vec<String> = headers
        .get_all("Cookie")
        .flat_map(|value| value.split(';'))
        .filter_map(name)
        .collect();
    let kept: Vec<&str> = stored
        .split("; ")
        .filter(|cookie| name(cookie).is_none_or(|name| !typed.contains(&name)))
        .collect();
    kept.join("; ")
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

#[cfg(test)]
mod tests {
    use s1post_core::{Body, WireUrl};

    use super::*;

    fn cookies_sent(typed: &[(&str, &str)], stored: &str) -> Vec<(String, String)> {
        let request = Request {
            method: "GET".into(),
            url: WireUrl {
                scheme: "http".into(),
                username: None,
                password: None,
                host: "a".into(),
                port: None,
                path: "/".into(),
                query: None,
                fragment: None,
            },
            headers: typed.iter().copied().collect(),
            body: Body::empty(),
        };
        let sent = outgoing(&request, false, Some(stored.into())).headers;
        let pairs = sent.iter().filter(|h| h.name != "Host");
        pairs.map(|h| (h.name.clone(), h.value.clone())).collect()
    }

    #[test]
    fn stored_cookies_join_the_typed_header_in_place() {
        for (typed, sent) in [
            ("z=9; a=mine", "z=9; a=mine; b=2"),
            (" a = mine;b=", " a = mine;b="),
            ("q=1;", "q=1; a=1; b=2"),
            ("", "a=1; b=2"),
            ("a", "a; a=1; b=2"),
        ] {
            let headers = [("X-1", "1"), ("cookie", typed), ("X-2", "2")];
            let expected = [("X-1", "1"), ("cookie", sent), ("X-2", "2")]
                .map(|(name, value)| (name.to_owned(), value.to_owned()));
            assert_eq!(cookies_sent(&headers, "a=1; b=2"), expected, "{typed:?}");
        }
    }

    #[test]
    fn stored_cookies_look_at_every_typed_header() {
        let sent = cookies_sent(&[("Cookie", "a=x"), ("cookie", "c=3")], "a=1; b=2");
        assert_eq!(sent[0].1, "a=x");
        assert_eq!(sent[1].1, "c=3; b=2");
        assert_eq!(sent.len(), 2);
    }
}
