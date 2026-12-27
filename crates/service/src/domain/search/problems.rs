//! Những gì sẽ hỏng sau khi thay, để hỏi lại người dùng trước khi làm.

use std::collections::HashSet;

use s1post_inspect::json;
use s1post_store::{BodyDoc, BodyKind, Doc, PayloadKind};
use serde::Serialize;
use ts_rs::TS;

use super::change::Change;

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
            Doc::Folder(_)
            | Doc::Request(_)
            | Doc::Dataset(_)
            | Doc::WebSocket(_)
            | Doc::Grpc(_)
            | Doc::Mock(_) => return vec![],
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
    if let (Some(before), Some(after)) = (before.common(), after.common()) {
        add(
            ReplaceProblem::EmptyAddress,
            before.url.trim().is_empty(),
            after.url.trim().is_empty(),
        );
    }
    let newly = broken_json(before).into_iter().zip(broken_json(after));
    let broken = newly.into_iter().any(|(before, after)| !before && after);
    add(ReplaceProblem::BrokenJson, false, broken);
    problems
}

/// Mỗi chỗ phải là JSON trong phần tử, kèm việc nó đang sai cú pháp hay không.
fn broken_json(doc: &Doc) -> Vec<bool> {
    match doc {
        Doc::Request(doc) => {
            let saved = doc.saved_bodies.iter().map(|saved| &saved.body);
            std::iter::once(&doc.body)
                .chain(saved)
                .map(is_broken_body)
                .collect()
        }
        Doc::WebSocket(doc) => {
            let message = (doc.message.kind, &doc.message.text);
            let saved = doc.messages.iter().map(|one| (one.kind, &one.text));
            std::iter::once(message)
                .chain(saved)
                .map(|(kind, text)| kind == PayloadKind::Json && is_broken(text))
                .collect()
        }
        Doc::Grpc(doc) => doc
            .messages
            .iter()
            .map(|one| is_broken(&one.text))
            .collect(),
        Doc::Collection(_)
        | Doc::Folder(_)
        | Doc::Environment(_)
        | Doc::Dataset(_)
        | Doc::Mock(_) => vec![],
    }
}

fn is_broken_body(body: &BodyDoc) -> bool {
    match body.kind {
        BodyKind::Json => is_broken(&body.text),
        BodyKind::GraphQl => is_broken(&body.variables),
        _ => false,
    }
}

/// JSON sai cú pháp. `{{biến}}` và ghi chú trong đó không tính là sai.
fn is_broken(text: &str) -> bool {
    !text.trim().is_empty() && json::pretty(text, "").is_err()
}
