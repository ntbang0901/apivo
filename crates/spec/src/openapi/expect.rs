//! Take a section in the shape it should have. A wrongly shaped one is skipped and reported, or the user would
//! think the spec never had it.

use crate::{
    files::Issue,
    read::{Node, Value},
};

pub(super) fn list<'a>(owner: &'a Node, key: &str, issues: &mut Vec<Issue>) -> &'a [Node] {
    let Some(node) = owner.get(key) else {
        return &[];
    };
    if !matches!(node.value, Value::List(_) | Value::Null) {
        let text = format!("{key} was skipped because it must be a list");
        issues.push(Issue::new(node.at, text));
    }
    node.list()
}

pub(super) fn group<'a>(
    owner: &'a Node,
    key: &str,
    issues: &mut Vec<Issue>,
) -> &'a [(Box<str>, Node)] {
    let Some(node) = owner.get(key) else {
        return &[];
    };
    if !matches!(node.value, Value::Map(_) | Value::Null) {
        let text = format!("{key} was skipped because it must be a mapping");
        issues.push(Issue::new(node.at, text));
    }
    node.entries()
}

/// A single element means the author forgot the list dash.
pub(super) fn one_or_many(node: &Node) -> &[Node] {
    if node.is_map() {
        std::slice::from_ref(node)
    } else {
        node.list()
    }
}
