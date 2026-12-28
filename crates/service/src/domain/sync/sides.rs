//! Trong một chỗ đụng, bản nào là bản kia và ai viết bản nào.

use s1post_sync::Asking;
use s1post_wire::{Content, Question};
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "who", rename_all = "camelCase")]
pub(super) enum Who {
    You,
    Person {
        name: String,
    },
    /// Máy này từng giữ bản đó, ai viết thì không biết.
    Had,
    Unknown,
}

/// Một trong hai bản của câu hỏi.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Side {
    Mine,
    Theirs,
}

pub(super) fn has(content: &Content, question: &Question, side: Side) -> bool {
    let version = match side {
        Side::Mine => &question.mine,
        Side::Theirs => &question.theirs,
    };
    question
        .fields
        .iter()
        .all(|field| content.get(field) == version.get(field))
}

pub(super) fn writer(asking: &Asking, side: Side) -> Who {
    let named = if asking.by_theirs {
        Side::Theirs
    } else {
        Side::Mine
    };
    if side == named {
        if asking.by.is_empty() {
            return Who::Unknown;
        }
        return Who::Person {
            name: asking.by.clone(),
        };
    }
    match (asking.by_theirs, asking.had) {
        (true, _) => Who::You,
        (false, true) => Who::Had,
        (false, false) => Who::Unknown,
    }
}

/// Bên của câu hỏi khác với bản đang dùng.
pub(super) fn other_side(current: &Content, question: &Question) -> Side {
    if has(current, question, Side::Theirs) && !has(current, question, Side::Mine) {
        Side::Mine
    } else {
        Side::Theirs
    }
}

/// Bản kia: những phần đụng nhau lấy từ bên khác với bản đang dùng.
pub(super) fn other_of(current: &Content, question: &Question) -> Content {
    let pick = match other_side(current, question) {
        Side::Mine => &question.mine,
        Side::Theirs => &question.theirs,
    };
    if question.fields.iter().any(|field| field == "kind") {
        return pick.clone();
    }
    let mut other = current.clone();
    for field in &question.fields {
        match pick.get(field) {
            Some(value) => drop(other.insert(field.clone(), value.clone())),
            None => drop(other.shift_remove(field)),
        }
    }
    other
}
