//! The content of a message: the user writes it as text, and on the wire it is bytes.

use std::fmt::Write;

use base64::{
    Engine, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig, general_purpose::STANDARD},
};
use serde::{Deserialize, Serialize, de::IgnoredAny};
use ts_rs::TS;

/// How the content is written as text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PayloadKind {
    #[default]
    Text,
    Json,
    Xml,
    Html,
    /// Bytes written in base64.
    Base64,
    /// Bytes written in hexadecimal.
    Hex,
}

/// Bytes per line of hex.
const ROW: usize = 16;

/// The bytes sent when the user writes `text` as `kind`. JSON, XML and HTML go exactly as typed, even with
/// syntax errors.
pub fn encode(kind: PayloadKind, text: &str) -> Result<Vec<u8>, String> {
    match kind {
        PayloadKind::Text | PayloadKind::Json | PayloadKind::Xml | PayloadKind::Html => {
            Ok(text.as_bytes().to_vec())
        }
        PayloadKind::Base64 => from_base64(text),
        PayloadKind::Hex => from_hex(text),
    }
}

/// Content written as text for display.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Shown {
    pub kind: PayloadKind,
    pub text: String,
    /// The text is only the start of the content.
    pub cut: bool,
    /// Number of bytes of the whole content.
    pub size: usize,
}

/// A JSON object or array is JSON, other UTF-8 text is text, and anything else is shown byte by byte.
pub fn guess(bytes: &[u8]) -> PayloadKind {
    if std::str::from_utf8(bytes).is_err() {
        return PayloadKind::Hex;
    }
    let first = bytes.iter().find(|byte| !byte.is_ascii_whitespace());
    let is_json =
        matches!(first, Some(b'{' | b'[')) && serde_json::from_slice::<IgnoredAny>(bytes).is_ok();
    if is_json {
        PayloadKind::Json
    } else {
        PayloadKind::Text
    }
}

/// At most the first `limit` bytes, written in the guessed kind.
pub fn show(bytes: &[u8], limit: usize) -> Shown {
    show_as(guess(bytes), bytes, limit)
}

/// Like [`show`] when the kind is already known.
pub fn show_as(kind: PayloadKind, bytes: &[u8], limit: usize) -> Shown {
    let mut end = bytes.len().min(limit);
    let text = match kind {
        PayloadKind::Text | PayloadKind::Json | PayloadKind::Xml | PayloadKind::Html => {
            // Do not cut through a character.
            while end < bytes.len() && end > 0 && (bytes[end] & 0xc0) == 0x80 {
                end -= 1;
            }
            String::from_utf8_lossy(&bytes[..end]).into_owned()
        }
        PayloadKind::Base64 => STANDARD.encode(&bytes[..end]),
        PayloadKind::Hex => to_hex(&bytes[..end]),
    };
    Shown {
        kind,
        text,
        cut: end < bytes.len(),
        size: bytes.len(),
    }
}

fn to_hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 3);
    for (at, byte) in bytes.iter().enumerate() {
        if at > 0 {
            text.push(if at % ROW == 0 { '\n' } else { ' ' });
        }
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    let mut digits = Vec::with_capacity(text.len());
    for (line, row) in text.lines().enumerate() {
        for word in row.split_whitespace() {
            let bare = word.strip_prefix("0x").or_else(|| word.strip_prefix("0X"));
            let word = bare.unwrap_or(word);
            for char in word.chars() {
                let digit = char.to_digit(16).ok_or_else(|| {
                    format!(
                        "line {}: “{char}” is not a hexadecimal digit (0-9, a-f)",
                        line + 1
                    )
                })?;
                digits.push(digit as u8);
            }
        }
    }
    if digits.len() % 2 != 0 {
        return Err("odd number of hex digits; each byte needs two".into());
    }
    Ok(digits
        .chunks(2)
        .map(|pair| pair[0] << 4 | pair[1])
        .collect())
}

/// Also accepts the URL-safe alphabet, missing `=` and whitespace.
fn from_base64(text: &str) -> Result<Vec<u8>, String> {
    let mut letters = String::with_capacity(text.len());
    for (line, row) in text.lines().enumerate() {
        for char in row.chars().filter(|char| !char.is_whitespace()) {
            letters.push(match char {
                '-' => '+',
                '_' => '/',
                'A'..='Z' | 'a'..='z' | '0'..='9' | '+' | '/' | '=' => char,
                _ => {
                    let line = line + 1;
                    return Err(format!("line {line}: “{char}” is not a base64 character"));
                }
            });
        }
    }
    let letters = letters.trim_end_matches('=');
    let engine = GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_padding_mode(DecodePaddingMode::Indifferent)
            .with_decode_allow_trailing_bits(true),
    );
    engine.decode(letters).map_err(|_| {
        "the base64 has missing or extra characters; copy the whole value again".into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_text_is_sent_as_it_is() {
        let broken = "{\n  \"giá\": 9007199254740993, }";
        assert_eq!(
            encode(PayloadKind::Json, broken).unwrap(),
            broken.as_bytes()
        );
        assert_eq!(encode(PayloadKind::Text, "").unwrap(), b"");
        assert_eq!(
            encode(PayloadKind::Xml, "<a> 😀").unwrap(),
            "<a> 😀".as_bytes()
        );
    }

    #[test]
    fn hex_ignores_spaces_lines_and_prefixes() {
        let bytes = encode(PayloadKind::Hex, "0x48 0X65\n6c6C 6f\r\n").unwrap();
        assert_eq!(bytes, b"Hello");
        let odd = encode(PayloadKind::Hex, "48\n6").unwrap_err();
        assert!(odd.contains("odd"), "{odd}");
        let letter = encode(PayloadKind::Hex, "48\n6g").unwrap_err();
        assert!(
            letter.starts_with("line 2:") && letter.contains('g'),
            "{letter}"
        );
    }

    #[test]
    fn base64_accepts_the_url_form_and_missing_padding() {
        for text in ["+/8=", "+/8", "-_8", " +/\n8 = "] {
            assert_eq!(
                encode(PayloadKind::Base64, text).unwrap(),
                [0xfb, 0xff],
                "{text}"
            );
        }
        let letter = encode(PayloadKind::Base64, "aGk=\n!").unwrap_err();
        assert!(letter.starts_with("line 2:"), "{letter}");
        let short = encode(PayloadKind::Base64, "a").unwrap_err();
        assert!(short.contains("base64"), "{short}");
    }

    #[test]
    fn what_arrives_is_shown_as_json_text_or_hex() {
        let shown = show(br#"  {"a": [1]}"#, 100);
        assert_eq!(shown.kind, PayloadKind::Json);
        assert_eq!(shown.text, r#"  {"a": [1]}"#);
        assert!(!shown.cut);
        assert_eq!(show(b"12", 100).kind, PayloadKind::Text);
        assert_eq!(show(b"{a}", 100).kind, PayloadKind::Text);
        let binary = show(&[0xff; 17], 100);
        assert_eq!(binary.kind, PayloadKind::Hex);
        assert_eq!(binary.text, format!("{}ff\nff", "ff ".repeat(15)));
        assert_eq!(binary.size, 17);
    }

    #[test]
    fn a_long_message_is_cut_between_characters() {
        let shown = show("aăâ".as_bytes(), 4);
        assert_eq!(
            (shown.text.as_str(), shown.cut, shown.size),
            ("aă", true, 5)
        );
        assert_eq!(shown.kind, PayloadKind::Text);
        let json = format!("[\"{}\"]", "x".repeat(50));
        assert_eq!(show(json.as_bytes(), 8).kind, PayloadKind::Json);
        let binary = show_as(PayloadKind::Base64, &[0xfb; 6], 4);
        assert_eq!((binary.text.as_str(), binary.cut), ("+/v7+w==", true));
    }
}
