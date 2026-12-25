use std::borrow::Cow;

/// Bỏ chú thích `//` và `/* */` nằm ngoài chuỗi. Phần còn lại giữ nguyên từng ký tự, kể cả khi
/// nội dung không phải JSON hợp lệ.
pub(crate) fn strip_comments(text: &str) -> Cow<'_, str> {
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
    use super::*;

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
