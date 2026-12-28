//! Secrets written in quoted strings: Groovy and JavaScript code, incomplete JSON, XML attributes.
//! They are recognised by the name right before the string, so no language's syntax needs understanding.

use std::ops::Range;

use serde_json::Value;

use super::{Variables, hide_header};
use crate::looks_secret;

/// Positions of every `'…'` and `"…"` string, quotes included. Strings do not cross lines, so a stray quote
/// in a comment only throws off its own line.
pub(super) fn literals(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut found = vec![];
    let mut start = 0;
    while start < bytes.len() {
        let quote = bytes[start];
        let mut at = start + 1;
        start += 1;
        if !matches!(quote, b'"' | b'\'') {
            continue;
        }
        while let Some(&byte) = bytes.get(at) {
            match byte {
                b'\n' => break,
                b'\\' => at += 2,
                byte if byte == quote => {
                    found.push(start - 1..at + 1);
                    start = at + 1;
                    break;
                }
                _ => at += 1,
            }
        }
    }
    found
}

fn inside<'t>(text: &'t str, literal: &Range<usize>) -> &'t str {
    &text[literal.start + 1..literal.end - 1]
}

/// The name of value number `index`: `name = "…"`, `"name": "…"`, `name: ["…"]` or `call("name", "…")`.
fn name_of<'t>(text: &'t str, all: &[Range<usize>], index: usize) -> Option<&'t str> {
    let before = text[..all[index].start].trim_end();
    let before = before.strip_suffix('[').unwrap_or(before).trim_end();
    let previous = index.checked_sub(1).map(|index| &all[index]);
    if let Some(call) = before.strip_suffix(',') {
        let first = previous.filter(|one| one.end == call.trim_end().len())?;
        let opens = text[..first.start].trim_end().ends_with('(');
        return opens.then(|| inside(text, first));
    }
    let named = before.trim_end_matches(['=', ':', '!']);
    if named.len() == before.len() {
        return None;
    }
    let named = named.trim_end();
    if let Some(key) = previous.filter(|one| one.end == named.len()) {
        return Some(inside(text, key));
    }
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
    let start = named.len()
        - named
            .chars()
            .rev()
            .take_while(|c| is_part(*c))
            .map(char::len_utf8)
            .sum::<usize>();
    // `xmlns:key="…"` declares a prefix.
    let is_prefix = named[..start].ends_with("xmlns:");
    (!is_prefix && start < named.len()).then(|| &named[start..])
}

/// The text replacing `value`, `None` when it is not a secret.
fn hidden(variables: &mut Variables, name: Option<&str>, value: &str) -> Option<String> {
    if value.trim().is_empty() || value.contains("{{") || value.contains("${") {
        return None;
    }
    let is_login = name.is_some_and(|name| {
        ["authorization", "proxy-authorization", "cookie"]
            .iter()
            .any(|one| name.eq_ignore_ascii_case(one))
    });
    let carries_token = ["Bearer ", "Basic "].iter().any(|scheme| {
        let token = value.strip_prefix(scheme);
        token.is_some_and(|token| token.len() >= 8 && !token.contains(char::is_whitespace))
    });
    let changed = match name {
        Some(name) if is_login => hide_header(variables, name, value),
        _ if carries_token => hide_header(variables, "Authorization", value),
        Some(name) if looks_secret(name, "") => variables.hide(name, value),
        _ => return None,
    };
    (changed != value).then_some(changed)
}

/// Rewrite every secret string with `write`, which gets the old string with quotes and the text with variable names.
fn rewrite(
    variables: &mut Variables,
    text: &str,
    read: impl Fn(&str) -> String,
    write: impl Fn(char, &str) -> String,
) -> String {
    let all = literals(text);
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    // Later elements of the same secret list.
    let mut list: Option<(usize, &str)> = None;
    for (index, one) in all.iter().enumerate() {
        let follows = list.filter(|(end, _)| text[*end..one.start].trim() == ",");
        let name = follows
            .map(|(_, name)| name)
            .or_else(|| name_of(text, &all, index));
        list = name
            .filter(|_| follows.is_some() || text[..one.start].trim_end().ends_with('['))
            .map(|name| (one.end, name));
        let quote = if text[one.start..].starts_with('"') {
            '"'
        } else {
            '\''
        };
        if let Some(changed) = hidden(variables, name, &read(inside(text, one))) {
            out.push_str(&text[copied..one.start]);
            out.push_str(&write(quote, &changed));
            copied = one.end;
        }
    }
    out + &text[copied..]
}

/// The text to read or to send. Variables keep the form as written, escapes included, so putting them back
/// gives the same text as in the file.
pub fn hide_quoted(variables: &mut Variables, text: &str) -> String {
    rewrite(variables, text, str::to_owned, |quote, changed| {
        format!("{quote}{changed}{quote}")
    })
}

/// The script really runs: `{{variables}}` in a JavaScript string are not replaced, so wrap them in a call.
pub fn hide_script(variables: &mut Variables, code: &str) -> String {
    let read =
        |raw: &str| serde_json::from_str(&format!("\"{raw}\"")).unwrap_or_else(|_| raw.to_owned());
    rewrite(variables, code, read, |_, changed| replace_in(changed))
}

pub(super) fn replace_in(text: &str) -> String {
    format!("pm.variables.replaceIn({})", Value::String(text.to_owned()))
}

/// JSON passwords written as numbers: `"password": 12`.
pub(super) fn hide_numbers(variables: &mut Variables, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for key in literals(text) {
        let name = inside(text, &key);
        let lower = name.to_ascii_lowercase();
        if !["pass", "pwd"].iter().any(|one| lower.contains(one)) || !looks_secret(name, "") {
            continue;
        }
        let rest = &text[key.end..];
        let Some(value) = rest.trim_start().strip_prefix(':').map(str::trim_start) else {
            continue;
        };
        let digits = value.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            continue;
        }
        let start = text.len() - value.len();
        out.push_str(&text[copied..start]);
        out.push_str(&variables.hide(name, &value[..digits]));
        copied = start + digits;
    }
    out + &text[copied..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_before_a_string_decides_whether_it_is_hidden() {
        let mut variables = Variables::default();
        let code = "def pwd = 'a\\'b' // don't\n\
                    map = [user: 'an', \"token\": \"t1\", keys: ['x']]\n\
                    headers.put(\"Authorization\", \"Basic YW46MQ==\"); log(\"password\", x)\n\
                    if (secret != \"s1\" && name == \"n\") get(\"token\") // note \"password\" here";
        assert_eq!(
            hide_quoted(&mut variables, code),
            "def pwd = '{{pwd}}' // don't\n\
             map = [user: 'an', \"token\": \"{{token}}\", keys: ['x']]\n\
             headers.put(\"Authorization\", \"Basic {{basic_auth}}\"); log(\"password\", x)\n\
             if (secret != \"{{secret}}\" && name == \"n\") get(\"token\") // note \"password\" here"
        );
        assert_eq!(variables.list.len(), 4);
        assert_eq!(
            hide_script(
                &mut variables,
                "vars.put('apiKey', 'k\\u00e9'); x = { a: 'b' }"
            ),
            "vars.put('apiKey', pm.variables.replaceIn(\"{{apiKey}}\")); x = { a: 'b' }"
        );
        assert_eq!(variables.list[4].value, Some("ké".into()));
    }

    #[test]
    fn lists_and_numbers_are_hidden_too() {
        let mut variables = Variables::default();
        let json =
            r#"{"passwords_token": ["a1", "b2"], "names": ["a1"], "password": 123, "page": 4}"#;
        let text = hide_quoted(&mut variables, json);
        assert_eq!(
            hide_numbers(&mut variables, &text),
            r#"{"passwords_token": ["{{passwords_token}}", "{{passwords_token_2}}"], "names": ["a1"], "password": {{password}}, "page": 4}"#
        );
    }
}
