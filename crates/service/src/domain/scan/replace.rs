//! Thay một giá trị bằng tên biến trong một tài liệu.

use s1post_scan::{SHORT, walk};
use s1post_store::{Doc, VariableDoc};

use super::spots::Spot;
use crate::{ApiError, domain::search::change::rewrite};

/// Viết gì vào chỗ đang giữ giá trị.
pub(super) struct Replacement {
    pub value: String,
    /// `{{tên}}` hoặc `{{vault:tên}}`.
    pub reference: String,
    /// Đoạn mã lấy giá trị, thay cho chuỗi viết trong nháy ở script. `None` khi script không lấy được.
    pub script: Option<String>,
}

#[derive(Default)]
pub(super) struct Replaced {
    pub places: usize,
    /// Những ô còn giữ giá trị mà không thay được.
    pub left: Vec<String>,
}

/// Thay giá trị ở mọi ô của tài liệu. Giá trị ngắn dễ trùng chữ thường, nên chỉ thay ở ô chỉ chứa
/// nó và ở những chỗ đã được nhận là bí mật.
pub(super) fn replace(
    doc: &mut Doc,
    how: &Replacement,
    spots: &[Spot],
) -> Result<Replaced, ApiError> {
    let value = serde_json::to_value(&*doc)
        .map_err(|error| ApiError::internal(format!("could not read the item: {error}")))?;
    let mut done = Replaced::default();
    let mut texts = vec![];
    walk(&value, &mut |piece| {
        if !piece.text.contains(&how.value) {
            return;
        }
        let pointer = piece.pointer;
        let (text, places) = if pointer.starts_with("/scripts/") {
            in_script(piece.text, how)
        } else if !is_filled(doc, pointer, how) {
            (piece.text.to_owned(), 0)
        } else if how.value.chars().count() >= SHORT || piece.text == how.value {
            let places = piece.text.matches(&how.value).count();
            (piece.text.replace(&how.value, &how.reference), places)
        } else {
            at_spots(piece.text, pointer, how, spots)
        };
        let still_there = places == 0 || pointer.starts_with("/scripts/");
        if still_there && text.contains(&how.value) && how.value.chars().count() >= SHORT {
            done.left.push(pointer.to_owned());
        }
        if places > 0 {
            done.places += places;
            texts.push((pointer.to_owned(), text));
        }
    });
    if !texts.is_empty() {
        *doc = rewrite(doc, texts)?;
    }
    Ok(done)
}

/// Tên biến viết ở ô này có được thay bằng giá trị không. Mô tả và tên chỉ để đọc nên viết gì cũng được.
fn is_filled(doc: &Doc, pointer: &str, how: &Replacement) -> bool {
    let is_words = matches!(pointer, "/name" | "/description");
    match doc {
        Doc::Mock(_) => is_words,
        Doc::Dataset(_) => {
            let part = pointer
                .strip_prefix("/views/")
                .and_then(|rest| rest.split_once('/'));
            match part {
                // Như script, SQL không đọc được từ két.
                Some((_, "query")) => how.script.is_some(),
                Some((_, "description")) => true,
                _ => is_words,
            }
        }
        // Bảng kiểm tra so đúng chữ, không điền biến.
        Doc::Collection(_)
        | Doc::Folder(_)
        | Doc::Request(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Environment(_) => !pointer.starts_with("/checks/"),
    }
}

/// Trong script, chuỗi viết trong nháy được thay bằng lời gọi lấy biến.
fn in_script(text: &str, how: &Replacement) -> (String, usize) {
    let mut out = text.to_owned();
    let mut places = 0;
    if let Some(script) = &how.script {
        for quote in ['"', '\'', '`'] {
            let literal = format!("{quote}{}{quote}", how.value);
            places += out.matches(&literal).count();
            out = out.replace(&literal, script);
        }
    }
    (out, places)
}

fn at_spots(text: &str, pointer: &str, how: &Replacement, spots: &[Spot]) -> (String, usize) {
    let mut ranges: Vec<_> = spots
        .iter()
        .filter(|spot| spot.pointer == pointer && spot.value() == how.value)
        .map(|spot| spot.finding.range.clone())
        .collect();
    ranges.sort_by_key(|range| std::cmp::Reverse(range.start));
    let mut out = text.to_owned();
    for range in &ranges {
        out.replace_range(range.clone(), &how.reference);
    }
    (out, ranges.len())
}

/// Biến mà cả giá trị của nó là bí mật.
pub(super) fn holders<'a>(
    doc: &'a mut Doc,
    value: &'a str,
) -> impl Iterator<Item = &'a mut VariableDoc> {
    let variables = variables_mut(doc)
        .map(Vec::as_mut_slice)
        .unwrap_or_default();
    variables.iter_mut().filter(move |variable| {
        !variable.secret && variable.value.as_ref().is_some_and(|held| held == value)
    })
}

pub(super) fn variables(doc: &Doc) -> &[VariableDoc] {
    match doc {
        Doc::Collection(doc) => &doc.variables,
        Doc::Environment(doc) => &doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Dataset(_)
        | Doc::Mock(_) => &[],
    }
}

pub(super) fn variables_mut(doc: &mut Doc) -> Option<&mut Vec<VariableDoc>> {
    match doc {
        Doc::Collection(doc) => Some(&mut doc.variables),
        Doc::Environment(doc) => Some(&mut doc.variables),
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Dataset(_)
        | Doc::Mock(_) => None,
    }
}
