//! Tìm giá trị đứng sau một cái tên nghe như bí mật, ở những kiểu chữ mà `Redactor::body` không đọc:
//! XML, GraphQL, YAML và script. Chỉ dựa vào mặt chữ, nên che nhầm còn hơn bỏ sót.

use std::ops::Range;

use s1post_runner::{MASK, Redactor};

pub(super) fn hide_typed(text: &str) -> String {
    let mut shown = text.to_owned();
    // Thay từ cuối lên để các vị trí phía trước không bị lệch.
    for spot in typed_secrets(text).into_iter().rev() {
        shown.replace_range(spot, MASK);
    }
    shown
}

pub(super) fn typed_secrets(text: &str) -> Vec<Range<usize>> {
    let mut found = vec![];
    let mut at = 0;
    while let Some(start) = text[at..].find(is_word).map(|start| at + start) {
        at = end_of(text, start, |c| !is_word(c));
        let name = &text[start..at];
        let value = match text[..start].rfind('<') {
            Some(open)
                if text[open + 1..start]
                    .chars()
                    .all(|c| is_word(c) || c == ':') =>
            {
                in_element(text, at)
            }
            _ => after_sign(text, start, at),
        };
        let Some(value) = value.filter(|value| names_secret(name, &text[value.clone()])) else {
            continue;
        };
        at = value.end;
        found.push(value);
    }
    found
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-')
}

/// Giá trị trống hoặc là `{{biến}}` thì không có gì để che.
fn names_secret(name: &str, value: &str) -> bool {
    let is_plain = ["true", "false", "null", "undefined", MASK].contains(&value);
    !is_plain && Redactor::new().field(name, value) == MASK
}

fn end_of(text: &str, start: usize, stop: impl Fn(char) -> bool) -> usize {
    text[start..].find(stop).map_or(text.len(), |at| start + at)
}

/// Nội dung của `<password …>…</password>`, `end` là chỗ hết tên thẻ.
fn in_element(text: &str, end: usize) -> Option<Range<usize>> {
    const CDATA: &str = "<![CDATA[";
    let open = end + text[end..].find('>')?;
    if text[..open].ends_with('/') {
        return None;
    }
    let start = open + 1;
    match text[start..].strip_prefix(CDATA) {
        Some(rest) => {
            let start = start + CDATA.len();
            Some(start..start + rest.find("]]>").unwrap_or(rest.len()))
        }
        None => Some(start..end_of(text, start, |c| c == '<')),
    }
}

/// Giá trị trong `tên: "…"`, `tên = '…'`, `'tên', '…'` hoặc `tên: …`.
fn after_sign(text: &str, start: usize, end: usize) -> Option<Range<usize>> {
    // `$password: String!` của GraphQL khai báo kiểu của biến, không phải giá trị.
    if text[..start].ends_with('$') {
        return None;
    }
    let quote = |c: char| matches!(c, '"' | '\'' | '`');
    let closed = text[end..].trim_start_matches(|c| quote(c) || c == '\\');
    let is_quoted = closed.len() < text.len() - end;
    let rest = closed.trim_start();
    let rest = rest
        .strip_prefix([':', '='])
        // Tham số tiếp theo của một lời gọi: `set("token", "…")`.
        .or_else(|| rest.strip_prefix(',').filter(|_| is_quoted))?
        .trim_start_matches([' ', '\t']);
    let from = text.len() - rest.len();
    // JSON nằm trong một chuỗi: `{\"password\": \"…\"}`.
    if let Some(inner) = rest
        .strip_prefix('\\')
        .filter(|rest| rest.starts_with(quote))
    {
        let from = text.len() - inner.len() + 1;
        return Some(from..end_of(text, from, |c| c == '\\'));
    }
    let first = rest.chars().next()?;
    if quote(first) {
        let from = from + 1;
        return Some(from..string_end(text, from, first));
    }
    let is_value = is_word(first) && text[end..from].contains([':', '=']);
    let stop = |c: char| c.is_whitespace() || ",;&<>()[]{}\"'`".contains(c);
    is_value.then(|| from..end_of(text, from, stop))
}

/// Vị trí của dấu nháy đóng.
fn string_end(text: &str, from: usize, quote: char) -> usize {
    let mut is_escaped = false;
    for (at, c) in text[from..].char_indices() {
        if c == quote && !is_escaped {
            return from + at;
        }
        is_escaped = c == '\\' && !is_escaped;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_hidden_by_the_name_in_front_of_them() {
        for (text, shown) in [
            (
                "<a:Login><a:Password t=\"s\">mật khẩu 1</a:Password><User>an</User></a:Login>",
                "<a:Login><a:Password t=\"s\">****</a:Password><User>an</User></a:Login>",
            ),
            (
                "<token><![CDATA[a<b]]></token><secret/>",
                "<token><![CDATA[****]]></token><secret/>",
            ),
            (
                "<user name='an' password='a\\'b'/>",
                "<user name='an' password='****'/>",
            ),
            (
                "mutation { login(user: \"an\", password: \"x1\") { token } }",
                "mutation { login(user: \"an\", password: \"****\") { token } }",
            ),
            (
                r#""{\"password\": \"x 1\", \"a\": 1}""#,
                r#""{\"password\": \"****\", \"a\": 1}""#,
            ),
            (
                "user: an\nmật_khẩu: abc!d\nq: 1",
                "user: an\nmật_khẩu: ****\nq: 1",
            ),
            (
                "const apiKey = `k1`; pm.environment.set(\"token\", 'đ-2'); f('user', 'an')",
                "const apiKey = `****`; pm.environment.set(\"token\", '****'); f('user', 'an')",
            ),
        ] {
            assert_eq!(hide_typed(text), shown);
        }
    }

    #[test]
    fn what_is_not_a_value_stays() {
        for text in [
            "query($password: String!) { login(password: $password) { token expires } }",
            "<password></password><token>{{token}}</token>",
            r#"{"password": "", "token": null, "secret": {"a": 1}, "token_type": "bearer"}"#,
            "pm.response.json().token; if (password === cu) {}",
            "mật khẩu là gì?",
            "password",
            "password:",
            "<password",
            "",
        ] {
            assert_eq!(hide_typed(text), text);
        }
    }
}
