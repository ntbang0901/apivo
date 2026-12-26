use std::borrow::Cow;

use s1post_model::RequestDef;

/// Bỏ chú thích khi body raw là JSON. Postman xem `language` trước, chưa chọn thì xem header
/// `Content-Type` đầu tiên, kể cả khi dòng đó đang tắt.
pub(crate) fn strip_json_comments(def: &mut RequestDef) {
    let mut headers = def.headers.iter();
    let typed = headers.find(|header| header.key.trim().eq_ignore_ascii_case("content-type"));
    let Some(body) = def.body.as_mut().filter(|body| !body.disabled) else {
        return;
    };
    let is_json = match body.language.as_deref().unwrap_or_default() {
        "" => typed.is_some_and(|header| is_json(header.value.as_deref().unwrap_or_default())),
        language => language == "json",
    };
    if let Some(raw) = body.raw.as_mut().filter(|_| is_json)
        && let Cow::Owned(kept) = strip_comments(raw)
    {
        *raw = kept;
    }
}

/// So đúng chữ hoa chữ thường và cả khoảng trắng ở đầu, như Postman.
fn is_json(content_type: &str) -> bool {
    let kind = content_type.split(';').next().unwrap_or_default();
    kind.strip_prefix("application/")
        .is_some_and(|name| name.starts_with("json") || name.contains("+json"))
}

/// Bỏ chú thích `//` và `/* */` nằm ngoài chuỗi. Phần còn lại giữ nguyên từng ký tự, kể cả khi
/// nội dung không phải JSON hợp lệ.
fn strip_comments(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let mut kept = String::new();
    let mut copied = 0;
    let mut at = 0;
    let mut in_string = false;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if in_string => at += 1,
            b'"' => in_string = !in_string,
            b'/' if !in_string => {
                if let Some(end) = comment_end(text, at) {
                    kept.push_str(&text[copied..at]);
                    copied = end;
                    at = end;
                    continue;
                }
            }
            _ => {}
        }
        at += 1;
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    kept.push_str(&text[copied..]);
    Cow::Owned(kept)
}

/// Vị trí ngay sau chú thích bắt đầu ở `start`. Chú thích không đóng kéo tới hết chuỗi.
fn comment_end(text: &str, start: usize) -> Option<usize> {
    let end = match text.as_bytes().get(start + 1)? {
        b'/' => text[start..].find('\n').map(|at| start + at),
        b'*' => text[start + 2..].find("*/").map(|at| start + 2 + at + 2),
        _ => return None,
    };
    Some(end.unwrap_or(text.len()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_language_or_the_typed_header_tells_what_json_is() {
        let stripped = |language: Option<&str>, headers: &[(&str, bool)]| {
            let headers = headers.iter().map(|(value, disabled)| {
                json!({"key": "content-type", "value": value, "disabled": disabled})
            });
            let mut def = RequestDef::from_value(&json!({
                "url": "h",
                "header": headers.collect::<Vec<_>>(),
                "body": {"mode": "raw", "raw": "1//", "options": {"raw": {"language": language}}},
            }))
            .unwrap();
            strip_json_comments(&mut def);
            def.body.unwrap().raw.unwrap() == "1"
        };
        let json = ("application/json", false);
        let text = ("text/plain", false);
        for (language, headers, expected) in [
            (Some("json"), &[text][..], true),
            (Some("text"), &[json], false),
            (None, &[], false),
            (None, &[json], true),
            (Some(""), &[json], true),
            (None, &[text, json], false),
            (None, &[("application/json", true)], true),
            (None, &[("application/json; charset=utf-8", false)], true),
            (None, &[("application/json5", false)], true),
            (None, &[("application/hal+json ;q=1", false)], true),
            (None, &[("application/a; b=+json", false)], false),
            (None, &[("APPLICATION/JSON", false)], false),
            (None, &[(" application/json", false)], false),
            (None, &[("text/json", false)], false),
        ] {
            assert_eq!(
                stripped(language, headers),
                expected,
                "{language:?} {headers:?}"
            );
        }
    }

    /// Kết quả mong đợi lấy từ Postman.
    #[test]
    fn matches_postman() {
        for (input, expected) in [
            ("{\"a\":1}", "{\"a\":1}"),
            ("{\"a\":1 // x\n}", "{\"a\":1 \n}"),
            ("{\"a\":1 // x\r\n}", "{\"a\":1 \n}"),
            ("{/* x */\"a\":/*y*/1}", "{\"a\":1}"),
            ("{\"a\":\"q\\\"//z\"} // c", "{\"a\":\"q\\\"//z\"} "),
            ("{\"a\":1 /* c", "{\"a\":1 "),
            ("{\"a\":1,} // c", "{\"a\":1,} "),
            ("// x", ""),
            ("{a // c\n", "{a \n"),
            ("{\"a\":[1,2 /*,3*/ ]}", "{\"a\":[1,2  ]}"),
        ] {
            assert_eq!(strip_comments(input), expected, "{input}");
        }
    }

    #[test]
    fn leaves_text_without_comments_alone() {
        for text in [
            "{\"a\":\"http://x.y/*z*/ // t\"}",
            "{\"a\":1 # c\n}",
            "{\"đường dẫn\":\"\\\\// ữ\"}",
            "1/2",
            "/",
            "",
        ] {
            assert!(
                matches!(strip_comments(text), Cow::Borrowed(same) if same == text),
                "{text}"
            );
        }
    }

    #[test]
    fn keeps_vietnamese_around_comments() {
        assert_eq!(
            strip_comments("{\"tên\":/*ữ*/\"Đỗ\"}//ữ"),
            "{\"tên\":\"Đỗ\"}"
        );
    }
}
