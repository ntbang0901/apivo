//! Passwords and tokens in XML bodies: leaf element text and attribute values whose names look secret.
//! Only that span changes, the rest is kept byte for byte.

use std::ops::Range;

use super::address::worth_masking;

type Changes = Vec<(Range<usize>, String)>;
type Change<'a> = &'a mut dyn FnMut(&str, &str) -> Option<String>;

pub(super) fn hide(text: &mut String, change: Change) {
    if !text.trim_start().starts_with('<') {
        return;
    }
    let mut changes = Changes::new();
    let mut at = 0;
    while let Some(open) = text[at..].find('<').map(|found| at + found) {
        if text[open..].starts_with("<!--") {
            at = text[open..]
                .find("-->")
                .map_or(text.len(), |end| open + end + 3);
            continue;
        }
        let Some(close) = tag_end(text, open) else {
            break;
        };
        at = close + 1;
        let tag = &text[open + 1..close];
        if tag.starts_with(['/', '!', '?']) {
            continue;
        }
        let name_end = tag
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(tag.len());
        for (name, value) in attributes(&tag[name_end..]) {
            let start = open + 1 + name_end;
            let value = start + value.start..start + value.end;
            keep(text, local(name), value, change, &mut changes);
        }
        if !tag.ends_with('/')
            && let Some(content) = leaf(text, close + 1, &tag[..name_end])
        {
            keep(text, local(&tag[..name_end]), content, change, &mut changes);
        }
    }
    for (range, new) in changes.into_iter().rev() {
        text.replace_range(range, &new);
    }
}

fn keep(text: &str, name: &str, at: Range<usize>, change: Change, changes: &mut Changes) {
    let raw = &text[at.clone()];
    let value = raw.trim();
    if !worth_masking(name, value) {
        return;
    }
    if let Some(new) = change(name, value) {
        let start = at.start + raw.len() - raw.trim_start().len();
        changes.push((start..start + value.len(), new));
    }
}

/// `wsse:Password` is the `Password` element.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The `>` closing the start tag opened at `open`, ignoring those inside attribute values.
fn tag_end(text: &str, open: usize) -> Option<usize> {
    let mut quote = None;
    for (at, letter) in text[open..].char_indices() {
        match (quote, letter) {
            (None, '>') => return Some(open + at),
            (None, '"' | '\'') => quote = Some(letter),
            (Some(mark), letter) if mark == letter => quote = None,
            _ => {}
        }
    }
    None
}

/// Name and value position of each attribute.
fn attributes(tag: &str) -> Vec<(&str, Range<usize>)> {
    let mut found = vec![];
    let mut at = 0;
    while let Some(equals) = tag[at..].find('=').map(|found| at + found) {
        let name = tag[at..equals].trim();
        let value = tag[equals + 1..].trim_start();
        let Some(mark) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            break;
        };
        let start = tag.len() - value.len() + 1;
        let Some(length) = tag[start..].find(mark) else {
            break;
        };
        found.push((name, start..start + length));
        at = start + length + 1;
    }
    found
}

/// Text of an element holding only text, or the content of its only `CDATA`.
fn leaf(text: &str, start: usize, name: &str) -> Option<Range<usize>> {
    let rest = &text[start..];
    let end_tag = format!("</{name}");
    if let Some(data) = rest.trim_start().strip_prefix("<![CDATA[") {
        let from = text.len() - data.len();
        let length = data.find("]]>")?;
        return data[length + 3..]
            .trim_start()
            .starts_with(&end_tag)
            .then(|| from..from + length);
    }
    let length = rest.find('<')?;
    rest[length..]
        .starts_with(&end_tag)
        .then(|| start..start + length)
}
