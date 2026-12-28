use std::time::{Duration, Instant};

use super::{
    Change, ChangeKind, Diff, Form, MOST,
    align::{Block, blocks},
    print::cut,
};

/// Each run of consecutive differing lines is one difference.
pub(super) fn compare(left: &str, right: &str, hidden: &str, limit: Duration) -> Diff {
    let (own, other): (Vec<_>, Vec<_>) = (left.lines().collect(), right.lines().collect());
    let mut diff = Diff {
        form: Form::Text,
        left: own.join("\n"),
        right: other.join("\n"),
        ..Diff::default()
    };
    for block in blocks(&own, &other, Instant::now() + limit) {
        let Block::Other(a, b) = block else {
            continue;
        };
        let (a_lines, b_lines) = (&own[a.clone()], &other[b.clone()]);
        let mut pairs = a_lines.iter().zip(b_lines);
        if a.len() == b.len() && pairs.all(|(left, right)| matches_hidden(left, right, hidden)) {
            continue;
        }
        diff.count += 1;
        if diff.changes.len() == MOST {
            continue;
        }
        let kind = match (a.is_empty(), b.is_empty()) {
            (true, _) => ChangeKind::Added,
            (_, true) => ChangeKind::Removed,
            _ => ChangeKind::Changed,
        };
        let shown = |lines: &[&str]| (!lines.is_empty()).then(|| cut(&lines.join("\n")));
        diff.changes.push(Change {
            kind,
            path: String::new(),
            pattern: String::new(),
            left: shown(a_lines),
            right: shown(b_lines),
            left_line: (!a.is_empty()).then_some(a.start + 1),
            right_line: (!b.is_empty()).then_some(b.start + 1),
        });
    }
    diff
}

/// Two texts are equal if every masked place counts as any run of text.
pub(super) fn matches_hidden(left: &str, right: &str, hidden: &str) -> bool {
    !hidden.is_empty() && (fits(left, right, hidden) || fits(right, left, hidden))
}

fn fits(pattern: &str, text: &str, hidden: &str) -> bool {
    let parts: Vec<_> = pattern.split(hidden).collect();
    let [first, parts @ .., last] = parts.as_slice() else {
        return false;
    };
    let Some(mut rest) = text.strip_prefix(*first) else {
        return false;
    };
    for part in parts {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(*last)
}
