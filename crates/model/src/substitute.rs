use std::{collections::HashSet, ops::Range};

use serde_json::Value;

/// At most this many substitution passes. Changing it changes the result for deeply nested variables.
const MAX_PASSES: usize = 19;

/// A variable that refers to itself several times multiplies the text on each pass; stop once it grew this
/// much. The first pass does not count: one variable may hold a whole large file.
const MAX_GROWTH: usize = 64 << 20;

/// Where variable values are looked up.
pub trait Lookup {
    fn get(&self, name: &str) -> Option<String>;
}

impl<F: Fn(&str) -> Option<String>> Lookup for F {
    fn get(&self, name: &str) -> Option<String> {
        self(name)
    }
}

/// Replaces `{{name}}` in a string, including nested ones like `{{a{{b}}}}`.
/// A name not found stays as written and is added to `missing`, once.
pub fn substitute(text: &str, lookup: &dyn Lookup, missing: &mut Vec<String>) -> String {
    let Some(mut text) = one_pass(text, lookup, missing, usize::MAX) else {
        return text.to_owned();
    };
    let limit = text.len() + MAX_GROWTH;
    for _ in 1..MAX_PASSES {
        match one_pass(&text, lookup, missing, limit) {
            Some(next) => text = next,
            None => break,
        }
        if text.len() > limit {
            break;
        }
    }
    text
}

/// `None` when nothing was replaced. When the result would exceed `limit`, the rest is left as is.
fn one_pass(
    text: &str,
    lookup: &dyn Lookup,
    missing: &mut Vec<String>,
    limit: usize,
) -> Option<String> {
    let mut out = String::new();
    let mut copied = 0;
    let mut at = 0;
    // Some bodies hold tens of thousands of unknown names, so do not scan `missing` linearly.
    let mut known: Option<HashSet<String>> = None;
    while let Some(token) = next_token(text, at) {
        at = token.end;
        let name = &text[token.start + 2..token.end - 2];
        match lookup.get(name) {
            Some(value) => {
                out.push_str(&text[copied..token.start]);
                out.push_str(&value);
                copied = token.end;
                if out.len() > limit {
                    break;
                }
            }
            None => {
                let known = known.get_or_insert_with(|| missing.iter().cloned().collect());
                if known.insert(name.to_owned()) {
                    missing.push(name.to_owned());
                }
            }
        }
    }
    (copied > 0).then(|| out + &text[copied..])
}

/// Substitutes variables in every string inside a JSON value.
pub(crate) fn substitute_value(
    value: &Value,
    lookup: &dyn Lookup,
    missing: &mut Vec<String>,
) -> Value {
    match value {
        Value::String(text) => Value::String(substitute(text, lookup, missing)),
        Value::Array(items) => items
            .iter()
            .map(|item| substitute_value(item, lookup, missing))
            .collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), substitute_value(value, lookup, missing)))
            .collect(),
        other => other.clone(),
    }
}

/// The names of the variables still in the string.
pub fn variable_names(text: &str) -> impl Iterator<Item = &str> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let token = next_token(text, at)?;
        at = token.end;
        Some(&text[token.start + 2..token.end - 2])
    })
}

/// The position of the next `{{name}}`. A name holds no braces, so with nested variables the innermost one
/// is seen first.
pub(crate) fn next_token(text: &str, from: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let mut at = from;
    while let Some(open) = text[at..].find("{{") {
        let start = at + open;
        let name = start + 2;
        let brace = name + text[name..].find(['{', '}'])?;
        if bytes[brace..].starts_with(b"}}") {
            return Some(start..brace + 2);
        }
        at = if brace == name { start + 1 } else { brace };
    }
    None
}

/// The characters outside any `{{name}}`, with positions. A variable name may contain `/`, `?`, `:`…
/// so they must be skipped when splitting a URL.
pub(crate) fn outside_tokens(text: &str) -> impl DoubleEndedIterator<Item = (usize, char)> {
    let mut found = vec![];
    let mut at = 0;
    loop {
        let token = next_token(text, at);
        let end = token.as_ref().map_or(text.len(), |token| token.start);
        found.extend(text[at..end].char_indices().map(|(i, c)| (at + i, c)));
        match token {
            Some(token) => at = token.end,
            None => return found.into_iter(),
        }
    }
}

/// Splits at every `separator` outside `{{name}}`.
pub(crate) fn split_outside(text: &str, separator: char) -> Vec<&str> {
    let mut parts = vec![];
    let mut start = 0;
    for (at, _) in outside_tokens(text).filter(|(_, c)| *c == separator) {
        parts.push(&text[start..at]);
        start = at + separator.len_utf8();
    }
    parts.push(&text[start..]);
    parts
}

/// Splits in two at the first `separator` outside `{{name}}`.
pub(crate) fn split_once_outside(text: &str, separator: char) -> Option<(&str, &str)> {
    let (at, _) = outside_tokens(text).find(|(_, c)| *c == separator)?;
    Some((&text[..at], &text[at + separator.len_utf8()..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_only_outside_variables() {
        assert_eq!(
            split_outside("a/{{b/c}}/{d/e}", '/'),
            ["a", "{{b/c}}", "{d", "e}"]
        );
        assert_eq!(
            split_once_outside("{{a:b}}:c:d", ':'),
            Some(("{{a:b}}", "c:d"))
        );
        assert_eq!(split_once_outside("{{a:b}}", ':'), None);
        assert_eq!(split_outside("", '/'), [""]);
    }

    #[test]
    fn finds_the_innermost_variable() {
        let token = |text| next_token(text, 0).map(|range| &text[range]);
        assert_eq!(token("{{a{{b}}}}"), Some("{{b}}"));
        assert_eq!(token("{{{a}}}"), Some("{{a}}"));
        assert_eq!(token("{{a}b}}{{ c }}"), Some("{{ c }}"));
        assert_eq!(token("{{a}"), None);
        let names: Vec<_> = variable_names("{{a}}/{{b{{c}}}}/{{a}}").collect();
        assert_eq!(names, ["a", "c", "a"]);
    }
}
