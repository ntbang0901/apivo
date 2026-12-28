use serde::de::IgnoredAny;

use crate::text::{Style, Tone};

/// Line breaks and indentation for JSON. `None` when the text is not JSON.
///
/// Only whitespace changes: numbers and strings keep every character, because parsing and writing would turn
/// `1.0` into `1` and round large numbers.
pub fn json(text: &str, style: Style) -> Option<String> {
    serde_json::from_str::<IgnoredAny>(text).ok()?;
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0;
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let token = &rest[..token_len(rest)];
        rest = rest[token.len()..].trim_start();
        match first {
            '{' | '[' => {
                out.push(first);
                if let Some(close) = rest.chars().next().filter(|c| matches!(c, '}' | ']')) {
                    out.push(close);
                    rest = rest[1..].trim_start();
                } else {
                    depth += 1;
                    new_line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth -= 1;
                new_line(&mut out, depth);
                out.push(first);
            }
            ',' => {
                out.push(',');
                new_line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            '"' if rest.starts_with(':') => out.push_str(&style.paint(Tone::Key, token)),
            '"' => out.push_str(&style.paint(Tone::Good, token)),
            '-' | '0'..='9' => out.push_str(&style.paint(Tone::Number, token)),
            _ => out.push_str(&style.paint(Tone::Word, token)),
        }
    }
    Some(out)
}

fn new_line(out: &mut String, depth: usize) {
    out.push('\n');
    out.extend(std::iter::repeat_n("  ", depth));
}

/// Length of the leading token. The text is known to be valid JSON.
fn token_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    match bytes[0] {
        b'"' => {
            let mut at = 1;
            while bytes[at] != b'"' {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            at + 1
        }
        b'{' | b'}' | b'[' | b']' | b',' | b':' => 1,
        _ => text
            .find(|c: char| c.is_whitespace() || matches!(c, ',' | ']' | '}'))
            .unwrap_or(text.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Style = Style {
        color: false,
        unicode: true,
    };

    fn plain(text: &str) -> Option<String> {
        json(text, PLAIN)
    }

    #[test]
    fn lays_out_nested_values() {
        assert_eq!(
            plain(r#"{"a":[1,{"b":null}],"c":{},"d":[ ]}"#).unwrap(),
            r#"{
  "a": [
    1,
    {
      "b": null
    }
  ],
  "c": {},
  "d": []
}"#
        );
    }

    #[test]
    fn keeps_every_character_of_numbers_and_strings() {
        for text in [
            "1.0",
            "12345678901234567890.123456789",
            "1E+400",
            r#""a\u0041\/ {\"x\": [1,2]} , : ""#,
            r#""tiếng Việt""#,
        ] {
            assert_eq!(plain(text).unwrap(), text);
        }
    }

    #[test]
    fn duplicate_keys_stay() {
        assert_eq!(
            plain(r#"{"a":1,"a":2}"#).unwrap(),
            "{\n  \"a\": 1,\n  \"a\": 2\n}"
        );
    }

    #[test]
    fn refuses_what_is_not_json() {
        for text in ["", "abc", "{\"a\":1", "[1,]", "{\"a\":1} x"] {
            assert_eq!(plain(text), None, "{text}");
        }
    }

    #[test]
    fn colours_keys_apart_from_strings() {
        let colour = Style {
            color: true,
            unicode: true,
        };
        assert_eq!(
            json(r#"{"k":"v","n":-1,"b":true}"#, colour).unwrap(),
            "{\n  \x1b[36m\"k\"\x1b[0m: \x1b[32m\"v\"\x1b[0m,\n  \x1b[36m\"n\"\x1b[0m: \x1b[33m-1\x1b[0m,\n  \x1b[36m\"b\"\x1b[0m: \x1b[35mtrue\x1b[0m\n}"
        );
    }
}
