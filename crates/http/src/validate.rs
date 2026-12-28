//! Stops requests the server would misread before they are sent.

use s1post_core::{Header, Request};

use crate::{HttpError, error::tagged};

pub(crate) fn validate(request: &Request) -> Result<(), HttpError> {
    let invalid = |reason: &str, code: &str| Err(HttpError::InvalidRequest(tagged(reason, code)));
    if !is_token(&request.method) {
        return invalid(
            "a method may only contain letters, digits and hyphens, with no spaces or line breaks",
            "ERR_INVALID_HTTP_TOKEN",
        );
    }
    let url = &request.url;
    match url.scheme.as_str() {
        "http" | "https" => {}
        "ws" | "wss" => {
            let reason = "this is a WebSocket address; an HTTP request needs http:// or https://";
            return invalid(reason, "ERR_INVALID_PROTOCOL");
        }
        other => {
            let reason = format!("the protocol \"{}\" is not supported", other.escape_debug());
            return invalid(&reason, "ERR_INVALID_PROTOCOL");
        }
    }
    if url.host.is_empty() {
        return invalid("the URL has no host name", "ERR_INVALID_URL");
    }
    if url
        .host
        .bytes()
        .any(|b| b <= b' ' || b == 0x7f || b"/\\?#@".contains(&b))
    {
        return invalid(
            "the host name in the URL has characters that are not allowed",
            "ERR_INVALID_URL",
        );
    }
    if url.target().bytes().any(|b| b <= b' ' || b == 0x7f) {
        return invalid(
            "the URL still has unencoded spaces, line breaks or control characters",
            "ERR_UNESCAPED_CHARACTERS",
        );
    }
    for header in &request.headers {
        if !is_token(&header.name) {
            let reason = format!(
                "the header name \"{}\" is not valid",
                header.name.escape_debug()
            );
            return invalid(&reason, "ERR_INVALID_HTTP_TOKEN");
        }
        if let Some(reason) = hidden_character(header) {
            return invalid(&reason, "ERR_INVALID_CHAR");
        }
    }
    Ok(())
}

/// Names only the character and its position, never the value: it is usually a token or password.
fn hidden_character(header: &Header) -> Option<String> {
    let mut characters = header.value.chars().enumerate();
    let (at, found) = characters.find(|(_, c)| c.is_ascii_control() && *c != '\t')?;
    let kind = match found {
        '\r' | '\n' => "a line break".to_owned(),
        other => format!("a hidden character U+{:04X}", other as u32),
    };
    let name = &header.name;
    Some(format!(
        "the value of header \"{name}\" has {kind} at position {}",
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
            ("s3cret\u{1}", "U+0001 at position 7"),
            ("\u{7f}s3cret", "U+007F at position 1"),
            ("s3cret\0", "U+0000"),
            ("s3cret\n", "line break"),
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
