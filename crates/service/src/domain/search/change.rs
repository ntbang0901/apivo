//! The new content of each item after replacing.

use std::{
    collections::{HashMap, HashSet},
    sync::atomic::AtomicBool,
};

use apivo_inspect::find::Finder;
use apivo_store::Doc;
use serde_json::Value;

use super::{
    hit::Ruler,
    places::{Piece, Place, value_text},
    replace::{HitPlace, ReplaceParams},
    scan::{self, Scan},
    settle,
    source::Source,
};
use crate::{ApiError, ErrorCode};

pub(super) struct Change {
    pub id: String,
    pub before: Doc,
    pub after: Doc,
    pub unsaved: bool,
    pub revision: Option<String>,
    pub hits: usize,
    /// Old and new names of variables renamed where declared.
    pub renamed: Vec<(String, String)>,
}

/// Documents before and after, only items where something is really replaced.
pub(super) fn changes(
    params: &ReplaceParams,
    finder: &Finder,
    sources: &[Source],
) -> Result<Vec<Change>, ApiError> {
    let scan = Scan {
        finder,
        places: &params.scope.filter.places,
        with: None,
        stopped: &AtomicBool::new(false),
        limit: 0,
    };
    let matches = scan.run(sources);
    if scan::stamp(sources, &matches) != params.stamp {
        return Err(ApiError::new(
            ErrorCode::Conflict,
            "the workspace just changed, so these results are out of date. Check them again, then replace",
        ));
    }
    let skip: HashMap<&str, Option<HashSet<&HitPlace>>> = params
        .skip
        .iter()
        .map(|item| {
            let hits = item.hits.as_ref().map(|hits| hits.iter().collect());
            (item.id.as_str(), hits)
        })
        .collect();
    let mut changes = vec![];
    for (source, matches) in sources.iter().zip(matches) {
        if matches.total == matches.secret || skip.get(source.id.as_str()) == Some(&None) {
            continue;
        }
        let skipped = skip.get(source.id.as_str()).and_then(Option::as_ref);
        let places = &params.scope.filter.places;
        changes.extend(changed(
            source,
            finder,
            &params.with,
            places,
            skipped,
            None,
        )?);
    }
    Ok(changes)
}

/// The document as someone who may not see everything sees it.
pub(super) type Shown<'a> = &'a dyn Fn(&Doc) -> Result<Value, ApiError>;

/// One item after replacing, `None` when nothing in it changes. Fields that `shown` hides part of
/// are left alone.
pub(super) fn changed(
    source: &Source,
    finder: &Finder,
    with: &str,
    places: &[Place],
    skipped: Option<&HashSet<&HitPlace>>,
    shown: Option<Shown<'_>>,
) -> Result<Option<Change>, ApiError> {
    let mut work = Work {
        finder,
        with,
        places,
        skipped,
        renamed: vec![],
        too_hard: false,
        texts: vec![],
    };
    source.visit(&mut |piece| work.piece(&piece));
    if let Some(shown) = shown.filter(|_| !work.texts.is_empty()) {
        let real = serde_json::to_value(source.doc.as_ref())?;
        let seen = shown(&source.doc)?;
        let is_whole = |one: &NewText| seen.pointer(&one.pointer) == real.pointer(&one.pointer);
        work.texts.retain(is_whole);
    }
    if work.texts.is_empty() {
        return Ok(None);
    }
    Ok(Some(Change {
        id: source.id.clone(),
        before: source.doc.as_ref().clone(),
        hits: work.texts.iter().map(|one| one.hits).sum(),
        after: work.apply(&source.doc)?,
        unsaved: source.unsaved,
        revision: source.revision.clone(),
        renamed: work.renamed,
    }))
}

struct NewText {
    pointer: String,
    text: String,
    hits: usize,
}

struct Work<'a> {
    finder: &'a Finder,
    with: &'a str,
    places: &'a [Place],
    skipped: Option<&'a HashSet<&'a HitPlace>>,
    renamed: Vec<(String, String)>,
    too_hard: bool,
    /// Each field that changes.
    texts: Vec<NewText>,
}

impl Work<'_> {
    fn piece(&mut self, piece: &Piece<'_>) {
        let is_wanted = self.places.is_empty() || self.places.contains(&piece.place);
        if !is_wanted || self.too_hard {
            return;
        }
        let text: &str = &piece.text;
        let Ok(found) = self.finder.find(text) else {
            // Stop exactly where the search stopped, so nothing unseen is replaced.
            self.too_hard = true;
            return;
        };
        if piece.secret || found.is_empty() {
            return;
        }
        let pointer = piece.at.pointer();
        let mut ruler = Ruler::default();
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        let mut hits = 0;
        for found in &found {
            let from = ruler.units(text, found.range.start);
            let place = HitPlace {
                pointer: pointer.clone(),
                from,
            };
            if self.skipped.is_some_and(|skipped| skipped.contains(&place)) {
                continue;
            }
            out.push_str(&text[copied..found.range.start]);
            out.push_str(&self.finder.replacement(text, found, self.with));
            copied = found.range.end;
            hits += 1;
        }
        if hits == 0 {
            return;
        }
        out.push_str(&text[copied..]);
        if piece.place == Place::Variables && pointer.ends_with("/name") && out != text {
            self.renamed.push((text.to_owned(), out.clone()));
        }
        self.texts.push(NewText {
            pointer,
            text: out,
            hits,
        });
    }

    fn apply(&mut self, doc: &Doc) -> Result<Doc, ApiError> {
        let texts = std::mem::take(&mut self.texts);
        rewrite(
            doc,
            texts
                .into_iter()
                .map(|one| (one.pointer, one.text))
                .collect(),
        )
    }
}

/// The document with new text in each field, each addressed by JSON pointer.
pub(crate) fn rewrite(doc: &Doc, texts: Vec<(String, String)>) -> Result<Doc, ApiError> {
    let broken = |error| ApiError::internal(format!("could not rebuild the item: {error}"));
    let mut value = serde_json::to_value(doc).map_err(broken)?;
    let is_changed = |prefix: &str| texts.iter().any(|(pointer, _)| pointer.starts_with(prefix));
    let (has_new_url, has_new_tags) = (is_changed("/url"), is_changed("/tags/"));
    for (pointer, text) in texts {
        let Some(old) = value.pointer_mut(&pointer) else {
            return Err(ApiError::internal(format!(
                "cannot find the field {pointer}"
            )));
        };
        *old = retyped(old, text);
    }
    let mut after = serde_json::from_value(value).map_err(broken)?;
    if has_new_tags {
        settle::tags(&mut after);
    }
    if has_new_url && let (Some(before), Some(after)) = (doc.common(), after.common_mut()) {
        settle::url(before.url, after);
    }
    Ok(after)
}

/// A number stays a number if the new text still reads as one.
fn retyped(old: &Value, text: String) -> Value {
    match old {
        Value::String(_) => Value::String(text),
        _ => serde_json::from_str(&text)
            .ok()
            .filter(|new: &Value| value_text(new) == text)
            .unwrap_or(Value::String(text)),
    }
}
