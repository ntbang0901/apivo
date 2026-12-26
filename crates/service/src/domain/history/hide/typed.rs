//! Tìm giá trị đứng sau một cái tên nghe như bí mật, ở những kiểu chữ mà `Redactor::body` không đọc:
//! XML, GraphQL, YAML và script. Chỉ dựa vào mặt chữ, nên che nhầm còn hơn bỏ sót.

use std::ops::Range;

use s1post_runner::{MASK, Redactor};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Writing {
    Body,
    /// Chữ không có dấu nháy là mã chứ không phải giá trị: `token = data.access_token`.
    Script,
}

pub(super) fn hide_typed(text: &str, writing: Writing) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut done = 0;
    for spot in typed_secrets(text, writing) {
        shown.push_str(&text[done..spot.start]);
        shown.push_str(MASK);
        done = spot.end;
    }
    shown + &text[done..]
}

pub(super) fn typed_secrets(text: &str, writing: Writing) -> Vec<Range<usize>> {
    let mut found = vec![];
    let mut at = 0;
    while let Some(start) = text[at..].find(is_word).map(|start| at + start) {
        at = end_of(text, start, |c| !is_word(c));
        let name = &text[start..at];
        // Chỉ lùi qua tiền tố của thẻ. Tìm `<` trong cả phần trước thì chữ dài vài MB chạy mãi không xong.
        let before = text[..start].trim_end_matches(|c| is_word(c) || c == ':');
        let value = match before.ends_with('<') {
            true => in_element(text, at),
            false => after_sign(text, start, at, writing),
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
    let redactor = Redactor::new();
    redactor.field(name, "x") == MASK && redactor.field(name, value) != value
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
fn after_sign(text: &str, start: usize, end: usize, writing: Writing) -> Option<Range<usize>> {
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
        .or_else(|| {
            rest.strip_prefix(',')
                .filter(|rest| is_quoted && !is_name(rest))
        })?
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
    let stop = |c: char| c.is_whitespace() || ",;&<>()[]{}\"'`".contains(c);
    let value = from..end_of(text, from, stop);
    let is_number = || text[value.clone()].bytes().all(|b| b.is_ascii_digit());
    let is_value = is_word(first)
        && text[end..from].contains([':', '='])
        && (writing == Writing::Body || is_number());
    is_value.then_some(value)
}

/// Chữ trong nháy đứng đầu là tên của ô kế tiếp, như `"value"` trong `"key": "token", "value": "…"`.
fn is_name(rest: &str) -> bool {
    let rest = rest.trim_start();
    let Some(first) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
        return false;
    };
    let end = string_end(rest, 1, first);
    let after = rest.get(end + 1..).unwrap_or_default();
    after.trim_start().starts_with(':')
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
                "headers: { Authorization: 'Bearer k1' }",
                "headers: { Authorization: '****' }",
            ),
            (
                "user: an\nmật_khẩu: abc!d\nq: 1",
                "user: an\nmật_khẩu: ****\nq: 1",
            ),
        ] {
            assert_eq!(hide_typed(text, Writing::Body), shown);
        }
    }

    #[test]
    fn megabytes_finish_in_time() {
        let row = r#"{"id":1,"title":"Đơn hàng","token":"k-1"},"#;
        let count = 5 * 1024 * 1024 / row.len();
        let start = std::time::Instant::now();
        let shown = hide_typed(&row.repeat(count), Writing::Body);
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
        assert_eq!(shown.matches(MASK).count(), count);
        assert!(!shown.contains("k-1"));
    }

    #[test]
    fn a_script_only_loses_its_literals() {
        for (text, shown) in [
            (
                "const apiKey = `k1`; pm.environment.set(\"token\", 'đ-2'); f('user', 'an')",
                "const apiKey = `****`; pm.environment.set(\"token\", '****'); f('user', 'an')",
            ),
            ("const password = 123456;", "const password = ****;"),
            (
                "const token = data.access_token || pm.response.json().token;",
                "const token = data.access_token || pm.response.json().token;",
            ),
            (
                "send(`<password>${mk}</password>`, { token: token, secret })",
                "send(`<password>****</password>`, { token: token, secret })",
            ),
        ] {
            assert_eq!(hide_typed(text, Writing::Script), shown);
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
            r#"[{"key":"token","value":""},{"name": "secret", "type" : "text"}]"#,
            "password",
            "password:",
            "<password",
            "",
        ] {
            assert_eq!(hide_typed(text, Writing::Body), text);
        }
    }
}
