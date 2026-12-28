//! Replaces a value with a variable name in a document.

use s1post_scan::{SHORT, walk};
use s1post_store::{Doc, VariableDoc};

use super::spots::Spot;
use crate::{ApiError, domain::search::change::rewrite};

/// What to write where the value was.
pub(super) struct Replacement {
    pub value: String,
    /// `{{name}}` or `{{vault:name}}`.
    pub reference: String,
    /// The code reading the value, replacing a quoted string in a script. `None` when scripts
    /// cannot read it.
    pub script: Option<String>,
}

#[derive(Default)]
pub(super) struct Replaced {
    pub places: usize,
    /// Fields still holding the value that could not be replaced.
    pub left: Vec<String>,
}

/// Replaces the value in every field of the document. Short values collide with ordinary text, so
/// only replace where a field holds just that and in places recognised as secret.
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

/// Whether a variable name written in this field is replaced by the value. Descriptions and names
/// are only read, so anything goes there.
fn is_filled(doc: &Doc, pointer: &str, how: &Replacement) -> bool {
    let is_words = matches!(pointer, "/name" | "/description");
    match doc {
        Doc::Mock(_) => is_words,
        Doc::Dataset(_) => {
            let part = pointer
                .strip_prefix("/views/")
                .and_then(|rest| rest.split_once('/'));
            match part {
                // Like scripts, SQL cannot read the vault.
                Some((_, "query")) => how.script.is_some(),
                Some((_, "description")) => true,
                _ => is_words,
            }
        }
        // The Tests table compares literally and substitutes nothing.
        Doc::Collection(_)
        | Doc::Folder(_)
        | Doc::Request(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Environment(_) => !pointer.starts_with("/checks/"),
    }
}

/// In scripts a quoted string is replaced by a call reading the variable.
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

/// A variable whose whole value is a secret.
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
