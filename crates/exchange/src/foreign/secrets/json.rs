//! Thay giá trị trong một đoạn JSON mà không viết lại phần còn lại.

use std::collections::HashMap;

use serde_json::Value;

use crate::looks_secret;

/// Thay giá trị của mọi khóa có tên giống bí mật.
pub(super) fn hide(text: &mut String, change: &mut dyn FnMut(&str, &str) -> Option<String>) {
    let Some(value) = parse(text) else {
        return;
    };
    let mut changes = HashMap::new();
    for (key, secret) in strings(&value) {
        // `token_type: "Bearer"` có chữ `token` trong tên mà không phải bí mật. Mật khẩu thì ngắn vẫn là
        // mật khẩu.
        let is_password = ["pass", "pwd"]
            .iter()
            .any(|word| key.to_ascii_lowercase().contains(word));
        let too_short = secret.len() < 8 && !is_password;
        if !looks_secret(key, "") || secret.is_empty() || too_short || secret.contains("{{") {
            continue;
        }
        if let Some(new) = change(key, secret) {
            changes.insert(secret.to_owned(), Value::String(new).to_string());
        }
    }
    replace_strings(text, &changes);
}

/// Cho sửa mọi câu GraphQL viết trong khóa `query`.
pub(super) fn each_query(text: &mut String, change: &mut dyn FnMut(&mut String)) {
    let Some(value) = parse(text) else {
        return;
    };
    let mut changes = HashMap::new();
    for (key, query) in strings(&value) {
        if key != "query" || !query.contains('(') {
            continue;
        }
        let mut changed = query.to_owned();
        change(&mut changed);
        if changed != query {
            changes.insert(query.to_owned(), Value::String(changed).to_string());
        }
    }
    replace_strings(text, &changes);
}

/// Dựng cả cây JSON của một body lớn chỉ để thấy không có gì thì quá chậm. Tên bí mật nào mà
/// `looks_secret` nhận cũng chứa một trong những mảnh này.
fn parse(text: &str) -> Option<Value> {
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
    let trimmed = text.trim_start();
    if !trimmed.starts_with(['{', '[']) || !PIECES.iter().any(|piece| trimmed.contains(piece)) {
        return None;
    }
    serde_json::from_str(trimmed).ok()
}

/// Mọi giá trị chuỗi kèm khóa của nó.
fn strings(value: &Value) -> Vec<(&str, &str)> {
    let mut found = vec![];
    let mut stack = vec![value];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    match value {
                        Value::String(text) => found.push((key.as_str(), text.as_str())),
                        _ => stack.push(value),
                    }
                }
            }
            Value::Array(list) => stack.extend(list),
            _ => {}
        }
    }
    found
}

/// Thay những chuỗi của một đoạn JSON đúng cú pháp theo giá trị sau khi giải mã, vì `\/` hay `\u…` làm
/// chữ trong file khác với giá trị.
fn replace_strings(text: &mut String, changes: &HashMap<String, String>) {
    if changes.is_empty() {
        return;
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(open) = text[at..].find('"').map(|found| at + found) {
        let mut close = open + 1;
        while close < bytes.len() && bytes[close] != b'"' {
            close += if bytes[close] == b'\\' { 2 } else { 1 };
        }
        let Some(literal) = text.get(open..=close) else {
            break;
        };
        let new = match literal.contains('\\') {
            true => serde_json::from_str::<String>(literal)
                .ok()
                .and_then(|value| changes.get(&value)),
            false => changes.get(&literal[1..literal.len() - 1]),
        };
        if let Some(new) = new {
            out.push_str(&text[copied..open]);
            out.push_str(new);
            copied = close + 1;
        }
        at = close + 1;
    }
    out.push_str(&text[copied..]);
    *text = out;
}
