//! Nội dung một tin nhắn: người dùng soạn ở dạng chữ, còn trên đường truyền là byte.

use std::fmt::Write;

use base64::{
    Engine, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig, general_purpose::STANDARD},
};
use serde::{Deserialize, Serialize, de::IgnoredAny};
use ts_rs::TS;

/// Cách viết nội dung thành chữ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PayloadKind {
    #[default]
    Text,
    Json,
    Xml,
    Html,
    /// Byte viết dạng base64.
    Base64,
    /// Byte viết dạng hệ mười sáu.
    Hex,
}

/// Số byte trên một dòng hex.
const ROW: usize = 16;

/// Byte đi trên đường truyền khi người dùng viết `text` theo kiểu `kind`. JSON, XML và HTML đi nguyên
/// như đã gõ, kể cả khi sai cú pháp.
pub fn encode(kind: PayloadKind, text: &str) -> Result<Vec<u8>, String> {
    match kind {
        PayloadKind::Text | PayloadKind::Json | PayloadKind::Xml | PayloadKind::Html => {
            Ok(text.as_bytes().to_vec())
        }
        PayloadKind::Base64 => from_base64(text),
        PayloadKind::Hex => from_hex(text),
    }
}

/// Một nội dung đã viết thành chữ để hiện.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Shown {
    pub kind: PayloadKind,
    pub text: String,
    /// Chữ chỉ là phần đầu của nội dung.
    pub cut: bool,
    /// Số byte của cả nội dung.
    pub size: usize,
}

/// Object hoặc mảng JSON thì là JSON, chữ UTF-8 khác là chữ, còn lại hiện từng byte.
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

/// Tối đa `limit` byte đầu, viết theo kiểu đoán được.
pub fn show(bytes: &[u8], limit: usize) -> Shown {
    show_as(guess(bytes), bytes, limit)
}

/// Như [`show`] khi đã biết kiểu.
pub fn show_as(kind: PayloadKind, bytes: &[u8], limit: usize) -> Shown {
    let mut end = bytes.len().min(limit);
    let text = match kind {
        PayloadKind::Text | PayloadKind::Json | PayloadKind::Xml | PayloadKind::Html => {
            // Không cắt ngang một ký tự.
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
                        "dòng {}: “{char}” không phải chữ số hệ mười sáu (0-9, a-f)",
                        line + 1
                    )
                })?;
                digits.push(digit as u8);
            }
        }
    }
    if digits.len() % 2 != 0 {
        return Err("số chữ số hex bị lẻ; mỗi byte cần đủ hai chữ số".into());
    }
    Ok(digits
        .chunks(2)
        .map(|pair| pair[0] << 4 | pair[1])
        .collect())
}

/// Nhận cả bảng chữ dùng trong URL, thiếu dấu `=` và có khoảng trắng.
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
                    return Err(format!("dòng {line}: “{char}” không phải ký tự base64"));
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
    engine
        .decode(letters)
        .map_err(|_| "base64 bị thiếu hoặc thừa ký tự; hãy chép lại cả đoạn".into())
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
        assert!(odd.contains("lẻ"), "{odd}");
        let letter = encode(PayloadKind::Hex, "48\n6g").unwrap_err();
        assert!(
            letter.starts_with("dòng 2:") && letter.contains('g'),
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
        assert!(letter.starts_with("dòng 2:"), "{letter}");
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
