//! Chặn trước khi gửi những request mà server sẽ hiểu sai.

use s1post_core::{Header, Request};

use crate::{HttpError, error::tagged};

pub(crate) fn validate(request: &Request) -> Result<(), HttpError> {
    let invalid = |reason: &str, code: &str| Err(HttpError::InvalidRequest(tagged(reason, code)));
    if !is_token(&request.method) {
        return invalid(
            "method chỉ được gồm chữ, số và dấu nối, không có dấu cách hay xuống dòng",
            "ERR_INVALID_HTTP_TOKEN",
        );
    }
    let url = &request.url;
    match url.scheme.as_str() {
        "http" | "https" => {}
        "ws" | "wss" => {
            let reason = "đây là địa chỉ WebSocket, request HTTP cần http:// hoặc https://";
            return invalid(reason, "ERR_INVALID_PROTOCOL");
        }
        other => {
            let reason = format!("không hỗ trợ giao thức \"{}\"", other.escape_debug());
            return invalid(&reason, "ERR_INVALID_PROTOCOL");
        }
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
        if let Some(reason) = hidden_character(header) {
            return invalid(&reason, "ERR_INVALID_CHAR");
        }
    }
    Ok(())
}

/// Chỉ nêu ký tự và vị trí, không in giá trị: đây thường là token hoặc mật khẩu.
fn hidden_character(header: &Header) -> Option<String> {
    let mut characters = header.value.chars().enumerate();
    let (at, found) = characters.find(|(_, c)| c.is_ascii_control() && *c != '\t')?;
    let kind = match found {
        '\r' | '\n' => "ký tự xuống dòng".to_owned(),
        other => format!("ký tự ẩn U+{:04X}", other as u32),
    };
    let name = &header.name;
    Some(format!(
        "giá trị của header \"{name}\" có {kind} ở vị trí {}",
        at + 1
    ))
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_characters_are_named_without_showing_the_value() {
        let reason = |value: &str| {
            hidden_character(&Header {
                name: "Authorization".into(),
                value: value.into(),
            })
        };
        for (value, expected) in [
            ("s3cret\u{1}", "U+0001 ở vị trí 7"),
            ("\u{7f}s3cret", "U+007F ở vị trí 1"),
            ("s3cret\0", "U+0000"),
            ("s3cret\n", "xuống dòng"),
        ] {
            let text = reason(value).unwrap();
            assert!(
                text.contains(expected) && text.contains("Authorization"),
                "{text}"
            );
            assert!(!text.contains("s3cret"), "{text}");
        }
        assert_eq!(reason("a\tb đường é"), None);
    }
}
