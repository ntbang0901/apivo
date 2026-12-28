//! Replace values in JSON text without rewriting the rest. Reads `"key": value` pairs one by one instead of
//! building the tree, so truncated bodies, concatenated JSON, SSE `data:` lines and JSON inside
//! HTML are still inspected.

use std::{borrow::Cow, ops::Range};

use serde_json::Value;

use super::address::{is_password, worth_masking};

type Change<'a> = &'a mut dyn FnMut(&str, &str) -> Option<String>;

/// Replace the value of every key whose name looks secret.
pub(super) fn hide(text: &mut String, change: Change) {
    if !may_hold_secrets(text) {
        return;
    }
    each_value(text, &mut |key, value| {
        let is_named = may_hold_secrets(key) && worth_masking(key, value.text());
        match value {
            Found::Text(secret) if is_named => change(key, secret),
            // Numbers under other names are usually codes or lifetimes, not keys.
            Found::Number(secret) if is_named && is_password(key) => change(key, secret),
            // Some APIs pack a whole JSON document into a string.
            Found::Text(inner) if inner.contains("\":") => {
                let mut new = inner.to_owned();
                hide(&mut new, &mut *change);
                (new != inner).then_some(new)
            }
            _ => None,
        }
    });
}

/// Allow editing every GraphQL query written under the `query` key.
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

/// Every name `looks_secret` accepts also contains one of these fragments. Checking every key of a large body just
/// to find nothing would be too slow.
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

/// Visit every pair whose value is a string or number, in file order. `change` receives the decoded value.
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
    /// Including both quotes.
    at: Range<usize>,
    is_closed: bool,
}

impl Literal {
    fn inside(&self) -> Range<usize> {
        self.at.start + 1..self.at.end - usize::from(self.is_closed)
    }
}

/// The string opened at `open`. `None` when that is not a quote, or a line break is met: then it is a stray quote in
/// ordinary text.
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

/// Where the value starts when a colon follows `at`.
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

/// The real text of a string's content, since `\/` or `\u…` make the file text differ from the value.
fn decoded(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') {
        return raw.into();
    }
    serde_json::from_str(&format!("\"{raw}\"")).map_or(raw.into(), Cow::Owned)
}
