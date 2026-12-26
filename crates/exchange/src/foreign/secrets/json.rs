//! Thay giá trị trong một đoạn JSON mà không viết lại phần còn lại. Đọc theo từng cặp `"khóa": giá trị`
//! chứ không dựng cả cây, nên body bị cắt cụt, nhiều JSON nối nhau, dòng `data:` của SSE hay JSON nằm
//! trong HTML vẫn được soi.

use std::{borrow::Cow, ops::Range};

use serde_json::Value;

use super::address::{is_password, worth_masking};

type Change<'a> = &'a mut dyn FnMut(&str, &str) -> Option<String>;

/// Thay giá trị của mọi khóa có tên giống bí mật.
pub(super) fn hide(text: &mut String, change: Change) {
    if !may_hold_secrets(text) {
        return;
    }
    each_value(text, &mut |key, value| {
        let is_named = may_hold_secrets(key) && worth_masking(key, value.text());
        match value {
            Found::Text(secret) if is_named => change(key, secret),
            // Số đứng dưới tên khác thường là mã hay thời hạn, không phải khóa.
            Found::Number(secret) if is_named && is_password(key) => change(key, secret),
            // Có API gói cả một JSON vào một chuỗi.
            Found::Text(inner) if inner.contains("\":") => {
                let mut new = inner.to_owned();
                hide(&mut new, &mut *change);
                (new != inner).then_some(new)
            }
            _ => None,
        }
    });
}

/// Cho sửa mọi câu GraphQL viết trong khóa `query`.
pub(super) fn each_query(text: &mut String, change: &mut dyn FnMut(&mut String)) {
    if !may_hold_secrets(text) {
        return;
    }
    each_value(text, &mut |key, value| {
        let query = value.text();
        if key != "query" || !query.contains('(') {
            return None;
        }
        let mut changed = query.to_owned();
        change(&mut changed);
        (changed != query).then_some(changed)
    });
}

/// Tên nào mà `looks_secret` nhận cũng chứa một trong những mảnh này. Soi từng khóa của một body lớn chỉ
/// để thấy không có gì thì quá chậm.
fn may_hold_secrets(text: &str) -> bool {
    const PIECES: [&str; 14] = [
        "oken",
        "OKEN",
        "ecret",
        "ECRET",
        "ey",
        "EY",
        "ass",
        "ASS",
        "wd",
        "WD",
        "redential",
        "REDENTIAL",
        "wt",
        "WT",
    ];
    PIECES.iter().any(|piece| text.contains(piece))
}

enum Found<'a> {
    Text(&'a str),
    Number(&'a str),
}

impl<'a> Found<'a> {
    fn text(&self) -> &'a str {
        match self {
            Self::Text(text) | Self::Number(text) => text,
        }
    }
}

/// Đi qua mọi cặp có giá trị là chuỗi hay số, theo thứ tự trong file. `change` nhận giá trị đã giải mã.
fn each_value(text: &mut String, change: &mut dyn FnMut(&str, Found) -> Option<String>) {
    let mut changes: Vec<(Range<usize>, String)> = vec![];
    let mut at = 0;
    while let Some(open) = text[at..].find('"').map(|found| at + found) {
        let Some(key) = string_at(text, open).filter(|key| key.is_closed) else {
            at = open + 1;
            continue;
        };
        at = key.at.end;
        let Some(start) = value_start(text, at) else {
            continue;
        };
        at = start;
        let key = decoded(&text[key.inside()]);
        if let Some(value) = string_at(text, start) {
            at = value.at.end;
            let raw = &text[value.inside()];
            if let Some(new) = change(&key, Found::Text(&decoded(raw))) {
                let mut new = Value::String(new).to_string();
                if !value.is_closed {
                    new.pop();
                }
                changes.push((value.at, new));
            }
        } else if let Some(length) = number_length(&text[start..]) {
            at = start + length;
            if let Some(new) = change(&key, Found::Number(&text[start..at])) {
                let is_variable = new.starts_with("{{");
                let new = match is_variable {
                    true => new,
                    false => Value::String(new).to_string(),
                };
                changes.push((start..at, new));
            }
        }
    }
    for (range, new) in changes.into_iter().rev() {
        text.replace_range(range, &new);
    }
}

struct Literal {
    /// Gồm cả hai dấu nháy.
    at: Range<usize>,
    is_closed: bool,
}

impl Literal {
    fn inside(&self) -> Range<usize> {
        self.at.start + 1..self.at.end - usize::from(self.is_closed)
    }
}

/// Chuỗi mở ở `open`. `None` khi ở đó không phải dấu nháy, hoặc gặp chỗ xuống dòng: đó là dấu nháy lẻ của
/// một đoạn chữ thường.
fn string_at(text: &str, open: usize) -> Option<Literal> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'"') {
        return None;
    }
    let mut at = open + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'"' => {
                return Some(Literal {
                    at: open..at + 1,
                    is_closed: true,
                });
            }
            b'\n' => return None,
            b'\\' => at += 2,
            _ => at += 1,
        }
    }
    Some(Literal {
        at: open..bytes.len(),
        is_closed: false,
    })
}

/// Chỗ giá trị bắt đầu khi sau `at` là dấu hai chấm.
fn value_start(text: &str, at: usize) -> Option<usize> {
    let rest = text[at..].trim_start().strip_prefix(':')?.trim_start();
    Some(text.len() - rest.len())
}

fn number_length(text: &str) -> Option<usize> {
    let end = text
        .find(|c: char| !c.is_ascii_digit() && !"+-.eE".contains(c))
        .unwrap_or(text.len());
    text[..end]
        .contains(|c: char| c.is_ascii_digit())
        .then_some(end)
}

/// Chữ thật của phần ruột một chuỗi, vì `\/` hay `\u…` làm chữ trong file khác với giá trị.
fn decoded(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') {
        return raw.into();
    }
    serde_json::from_str(&format!("\"{raw}\"")).map_or(raw.into(), Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden(text: &str) -> String {
        let mut text = text.to_owned();
        hide(&mut text, &mut |_, _| Some("***".to_owned()));
        text
    }

    #[test]
    fn json_that_does_not_parse_as_one_value_is_still_searched() {
        for (from, to) in [
            (
                r#"{"items":[1],"access_token":"abcd-1234","next":{"a":"#,
                r#"{"items":[1],"access_token":"***","next":{"a":"#,
            ),
            (
                r#"{"access_token":"abcd-1234-bị-cắt"#,
                r#"{"access_token":"***"#,
            ),
            (
                "{\"token\": \"abcd-1234\"}\n{\"token\": \"efgh-5678\"}",
                "{\"token\": \"***\"}\n{\"token\": \"***\"}",
            ),
            (
                "event: \"lẻ\ndata: {\"token\":\"abcd-1234\"}",
                "event: \"lẻ\ndata: {\"token\":\"***\"}",
            ),
            (
                r#"<script>boot({"jwt" : "abcd-1234"})</script>"#,
                r#"<script>boot({"jwt" : "***"})</script>"#,
            ),
            (
                r#"{"body":"{\"password\":\"abc\",\"a\":1}"}"#,
                r#"{"body":"{\"password\":\"***\",\"a\":1}"}"#,
            ),
        ] {
            assert_eq!(hidden(from), to);
        }
    }

    #[test]
    fn only_the_value_changes_not_a_key_or_field_with_the_same_text() {
        assert_eq!(
            hidden(
                r#"{"password":"password","kind":"password","pass":123456,"token_id":123456789}"#
            ),
            r#"{"password":"***","kind":"password","pass":"***","token_id":123456789}"#
        );
    }

    #[test]
    fn broken_text_ends_without_trouble() {
        for text in [
            "\"token\":",
            "\"token\":\"",
            "\"token\":\"\\",
            "\"token\":\"\\é",
            "\"",
            "\"\\",
        ] {
            hidden(text);
        }
    }
}
