//! Nội dung mới của từng phần tử sau khi thay, và những gì sẽ hỏng vì thế.

use std::{
    collections::{HashMap, HashSet},
    sync::atomic::AtomicBool,
};

use s1post_inspect::{find::Finder, json};
use s1post_store::{BodyDoc, BodyKind, Doc, RequestDoc};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::{
    hit::Ruler,
    places::{Piece, Place, value_text},
    replace::{HitPlace, ReplaceParams},
    scan::{self, Scan, Source},
    settle,
};
use crate::{ApiError, ErrorCode};

/// Điều sẽ hỏng sau khi thay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum ReplaceProblem {
    /// JSON đang đúng sẽ thành sai cú pháp.
    BrokenJson,
    EmptyName,
    EmptyAddress,
    EmptyVariable,
    /// Hai biến trong cùng một chỗ sẽ trùng tên.
    SameVariable,
}

pub(super) struct Change {
    pub id: String,
    pub before: Doc,
    pub after: Doc,
    pub unsaved: bool,
    pub revision: Option<String>,
    pub hits: usize,
    pub renamed: usize,
}

/// Tài liệu trước và sau khi thay, chỉ những phần tử thật sự có chỗ được thay.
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
            "workspace vừa đổi nên kết quả đang xem không còn đúng. Hãy xem lại rồi thay",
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
        let mut work = Work {
            finder,
            with: &params.with,
            places: &params.scope.filter.places,
            skipped,
            hits: 0,
            renamed: 0,
            too_hard: false,
            texts: vec![],
        };
        source.visit(&mut |piece| work.piece(&piece));
        if work.texts.is_empty() {
            continue;
        }
        changes.push(Change {
            id: source.id.clone(),
            before: source.doc.as_ref().clone(),
            after: work.apply(&source.doc)?,
            unsaved: source.unsaved,
            revision: source.revision.clone(),
            hits: work.hits,
            renamed: work.renamed,
        });
    }
    Ok(changes)
}

struct Work<'a> {
    finder: &'a Finder,
    with: &'a str,
    places: &'a [Place],
    skipped: Option<&'a HashSet<&'a HitPlace>>,
    hits: usize,
    renamed: usize,
    too_hard: bool,
    /// Chữ mới của từng ô.
    texts: Vec<(String, String)>,
}

impl Work<'_> {
    fn piece(&mut self, piece: &Piece<'_>) {
        let is_wanted = self.places.is_empty() || self.places.contains(&piece.place);
        if !is_wanted || self.too_hard {
            return;
        }
        let text: &str = &piece.text;
        let Ok(found) = self.finder.find(text) else {
            // Dừng đúng chỗ lần tìm đã dừng, để không thay những chỗ người dùng chưa được xem.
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
        self.hits += hits;
        if piece.place == Place::Variables && pointer.ends_with("/name") && out != text {
            self.renamed += 1;
        }
        self.texts.push((pointer, out));
    }

    fn apply(&mut self, doc: &Doc) -> Result<Doc, ApiError> {
        let broken = |error| ApiError::internal(format!("không dựng lại được phần tử: {error}"));
        let mut value = serde_json::to_value(doc).map_err(broken)?;
        let is_changed = |prefix: &str| {
            let mut pointers = self.texts.iter().map(|(pointer, _)| pointer);
            pointers.any(|pointer| pointer.starts_with(prefix))
        };
        let (has_new_url, has_new_tags) = (is_changed("/url"), is_changed("/tags/"));
        for (pointer, text) in self.texts.drain(..) {
            let Some(old) = value.pointer_mut(&pointer) else {
                return Err(ApiError::internal(format!("không thấy ô {pointer}")));
            };
            *old = retyped(old, text);
        }
        let mut after = serde_json::from_value(value).map_err(broken)?;
        if has_new_tags {
            settle::tags(&mut after);
        }
        if let (true, Doc::Request(before), Doc::Request(after)) = (has_new_url, doc, &mut after) {
            settle::url(&before.url, after);
        }
        Ok(after)
    }
}

/// Số vẫn là số nếu chữ mới còn đọc được thành số.
fn retyped(old: &Value, text: String) -> Value {
    match old {
        Value::String(_) => Value::String(text),
        _ => serde_json::from_str(&text)
            .ok()
            .filter(|new: &Value| value_text(new) == text)
            .unwrap_or(Value::String(text)),
    }
}

pub(super) fn problems(change: &Change) -> Vec<ReplaceProblem> {
    let mut problems = vec![];
    let mut add = |problem, before: bool, after: bool| {
        if !before && after {
            problems.push(problem);
        }
    };
    let (before, after) = (&change.before, &change.after);
    add(
        ReplaceProblem::EmptyName,
        before.name().trim().is_empty(),
        after.name().trim().is_empty(),
    );
    let names = |doc: &Doc| -> Vec<String> {
        let variables = match doc {
            Doc::Collection(doc) => &doc.variables,
            Doc::Environment(doc) => &doc.variables,
            Doc::Folder(_) | Doc::Request(_) => return vec![],
        };
        let used = variables.iter().filter(|variable| variable.enabled);
        used.map(|variable| variable.name.trim().to_owned())
            .collect()
    };
    let has_blank = |names: &[String]| names.iter().any(String::is_empty);
    let has_twins = |names: &[String]| {
        let mut seen = HashSet::new();
        names
            .iter()
            .any(|name| !name.is_empty() && !seen.insert(name))
    };
    let (old, new) = (names(before), names(after));
    add(
        ReplaceProblem::EmptyVariable,
        has_blank(&old),
        has_blank(&new),
    );
    add(
        ReplaceProblem::SameVariable,
        has_twins(&old),
        has_twins(&new),
    );
    if let (Doc::Request(before), Doc::Request(after)) = (before, after) {
        add(
            ReplaceProblem::EmptyAddress,
            before.url.trim().is_empty(),
            after.url.trim().is_empty(),
        );
        let bodies = |doc: &RequestDoc| -> Vec<bool> {
            let saved = doc.saved_bodies.iter().map(|saved| &saved.body);
            std::iter::once(&doc.body)
                .chain(saved)
                .map(is_broken)
                .collect()
        };
        let newly = bodies(before).into_iter().zip(bodies(after));
        let broken = newly.into_iter().any(|(before, after)| !before && after);
        add(ReplaceProblem::BrokenJson, false, broken);
    }
    problems
}

/// Body JSON sai cú pháp. `{{biến}}` và ghi chú trong đó không tính là sai.
fn is_broken(body: &BodyDoc) -> bool {
    let text = match body.kind {
        BodyKind::Json => &body.text,
        BodyKind::GraphQl => &body.variables,
        _ => return false,
    };
    !text.trim().is_empty() && json::pretty(text, "").is_err()
}
