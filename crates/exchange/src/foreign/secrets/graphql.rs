//! Tham số viết thẳng trong câu GraphQL, như `login(password: "…")`.

use std::ops::Range;

use super::{
    variable_name,
    vault::{Vault, worth_hiding},
};
use crate::looks_secret;

pub(super) fn hide(query: &mut String, vault: &mut Vault) {
    let found = tokens(query);
    let text = |at: &Range<usize>| &query[at.clone()];
    let mut changes: Vec<(Range<usize>, String)> = vec![];
    for (index, at) in found.iter().enumerate() {
        let literal = text(at);
        if literal.len() < 2 || !literal.starts_with('"') || literal.starts_with("\"\"\"") {
            continue;
        }
        let before = |by: usize| index.checked_sub(by).map_or("", |one| text(&found[one]));
        let name = match before(1) {
            ":" => before(2),
            // `$password: String! = "…"`: tên đứng sau dấu `$` gần nhất.
            "=" => found[..index]
                .iter()
                .rposition(|one| text(one) == "$")
                .and_then(|dollar| found.get(dollar + 1))
                .map_or("", text),
            _ => "",
        };
        let value = &literal[1..literal.len() - 1];
        if !looks_secret(name, "") || !worth_hiding(name, value) {
            continue;
        }
        if let Some(new) = vault.keep(value, &variable_name(name)) {
            changes.push((at.start + 1..at.end - 1, new));
        }
    }
    for (at, new) in changes.into_iter().rev() {
        query.replace_range(at, &new);
    }
}

/// Tên, chuỗi và từng dấu; bỏ khoảng trắng và chú thích. Chuỗi không đóng thì dừng ở đó.
fn tokens(query: &str) -> Vec<Range<usize>> {
    let bytes = query.as_bytes();
    let is_name = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut found = vec![];
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        match bytes[at] {
            b'#' => {
                while at < bytes.len() && bytes[at] != b'\n' {
                    at += 1;
                }
                continue;
            }
            b'"' if bytes[at..].starts_with(b"\"\"\"") => {
                let Some(length) = query[at + 3..].find("\"\"\"") else {
                    break;
                };
                at += length + 6;
            }
            b'"' => {
                at += 1;
                while at < bytes.len() && !matches!(bytes[at], b'"' | b'\n') {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                if bytes.get(at) != Some(&b'"') {
                    break;
                }
                at += 1;
            }
            byte if is_name(byte) => {
                while at < bytes.len() && is_name(bytes[at]) {
                    at += 1;
                }
            }
            byte if byte.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            _ => at += query[at..].chars().next().map_or(1, char::len_utf8),
        }
        found.push(start..at);
    }
    found
}
