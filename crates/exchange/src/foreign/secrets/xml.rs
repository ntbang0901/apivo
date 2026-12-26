//! Mật khẩu và token trong body XML: chữ của phần tử lá và giá trị thuộc tính có tên giống bí mật.
//! Chỉ đổi đúng đoạn đó, phần còn lại giữ nguyên từng byte.

use std::ops::Range;

use super::{
    variable_name,
    vault::{Vault, worth_hiding},
};
use crate::looks_secret;

type Changes = Vec<(Range<usize>, String)>;

pub(super) fn hide(text: &mut String, vault: &mut Vault) {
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
            keep(text, local(name), value, vault, &mut changes);
        }
        if !tag.ends_with('/')
            && let Some(content) = leaf(text, close + 1, &tag[..name_end])
        {
            keep(text, local(&tag[..name_end]), content, vault, &mut changes);
        }
    }
    for (range, new) in changes.into_iter().rev() {
        text.replace_range(range, &new);
    }
}

fn keep(text: &str, name: &str, at: Range<usize>, vault: &mut Vault, changes: &mut Changes) {
    let raw = &text[at.clone()];
    let value = raw.trim();
    if !looks_secret(name, "") || !worth_hiding(name, value) {
        return;
    }
    if let Some(new) = vault.keep(value, &variable_name(name)) {
        let start = at.start + raw.len() - raw.trim_start().len();
        changes.push((start..start + value.len(), new));
    }
}

/// `wsse:Password` là phần tử `Password`.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// Dấu `>` đóng thẻ mở ở `open`, không tính dấu nằm trong giá trị thuộc tính.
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

/// Tên và chỗ đứng của giá trị từng thuộc tính.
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

/// Chữ của phần tử chỉ chứa chữ, hoặc phần ruột của `CDATA` duy nhất trong nó.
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
