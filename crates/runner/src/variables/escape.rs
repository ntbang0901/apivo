//! Text produced by functions, files or responses must not be read as variables. Without this a server
//! returning `{{password}}` would get that variable's value.

use serde_json::Value;

/// Inserted between two `{`.
const GUARD: char = '\u{10F5E1}';

pub(super) fn escape(value: &str) -> String {
    if !value.contains("{{") {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len() + 8);
    let mut letters = value.chars().peekable();
    while let Some(letter) = letters.next() {
        out.push(letter);
        if letter == '{' && letters.peek() == Some(&'{') {
            out.push(GUARD);
        }
    }
    out
}

pub(super) fn unescape(value: &str) -> String {
    value.replace(GUARD, "")
}

pub(super) fn unescape_all(value: &mut Value) {
    match value {
        Value::String(text) => *text = unescape(text),
        Value::Array(items) => items.iter_mut().for_each(unescape_all),
        Value::Object(map) => {
            let fields = std::mem::take(map);
            map.extend(fields.into_iter().map(|(key, mut value)| {
                unescape_all(&mut value);
                (unescape(&key), value)
            }));
        }
        _ => {}
    }
}
