use std::{borrow::Cow, ops::Range};

/// File content into text: strip the BOM and accept UTF-16. Unknown bytes become replacement characters, so only use
/// this to guess the format or to read files that are text anyway.
pub fn decode(bytes: &[u8]) -> Cow<'_, str> {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| unit(*two))
            .collect();
        Cow::Owned(String::from_utf16_lossy(&units))
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [first, 0, ..] if *first != 0 => utf16(bytes, u16::from_le_bytes),
        [0, second, ..] if *second != 0 => utf16(bytes, u16::from_be_bytes),
        _ => {
            let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            String::from_utf8_lossy(text)
        }
    }
}

/// Names of the top-level keys of a JSON object, skimmed without building the tree. A truncated or invalid file
/// still yields the keys before the error, so the right format can report it.
pub fn top_keys(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut keys = vec![];
    let mut depth = 0_usize;
    let mut last: Option<Range<usize>> = None;
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'"' => {
                let start = at + 1;
                at = start;
                while at < bytes.len() && bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                last = (depth == 1 && at < bytes.len()).then_some(start..at);
            }
            b':' if depth == 1 => keys.extend(last.take().map(|key| &text[key])),
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            byte if depth == 0 && !byte.is_ascii_whitespace() => return vec![],
            _ => {}
        }
        at += 1;
    }
    keys
}

/// What follows the first `"key":` in a JSON file, empty when absent.
pub(crate) fn after_key<'a>(text: &'a str, key: &str) -> &'a str {
    let rest = text.split_once(&format!("\"{key}\""));
    let rest = rest.and_then(|(_, rest)| rest.trim_start().strip_prefix(':'));
    rest.map_or("", str::trim_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_outer_keys_are_listed() {
        let text =
            r#" {"info": {"name": "a: \"b\" }"}, "item": [{"x": 1}], "số 😀": "k", "event": null}"#;
        assert_eq!(top_keys(text), ["info", "item", "số 😀", "event"]);
        assert_eq!(top_keys("[1, 2]"), Vec::<&str>::new());
        assert_eq!(top_keys("curl https://a.b"), Vec::<&str>::new());
        assert_eq!(top_keys(""), Vec::<&str>::new());
    }

    #[test]
    fn a_truncated_file_still_shows_the_keys_before_the_break() {
        assert_eq!(
            top_keys(r#"{"info": {"name": "a"}, "item": [{"na"#),
            ["info", "item"]
        );
        assert_eq!(top_keys(r#"{"info": 1, "ite"#), ["info"]);
        assert_eq!(top_keys("{\"a\": \"\\"), ["a"]);
    }

    #[test]
    fn text_in_other_encodings_is_readable() {
        let utf16 = |unit: fn(u16) -> [u8; 2]| -> Vec<u8> {
            "\u{feff}{\"é\":1}".encode_utf16().flat_map(unit).collect()
        };
        assert_eq!(decode(&utf16(u16::to_le_bytes)), "{\"é\":1}");
        assert_eq!(decode(&utf16(u16::to_be_bytes)), "{\"é\":1}");
        assert_eq!(decode(&utf16(u16::to_le_bytes)[2..]), "{\"é\":1}");
        assert_eq!(decode(b"\xef\xbb\xbfabc"), "abc");
        assert_eq!(decode(b""), "");
    }
}
