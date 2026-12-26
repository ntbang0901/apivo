//! Lấy một mục theo đúng hình dạng của nó. Mục sai hình dạng thì bỏ qua và nói ra, vì người dùng sẽ
//! tưởng đặc tả vốn không có phần đó.

use crate::{
    files::Issue,
    read::{Node, Value},
};

pub(super) fn list<'a>(owner: &'a Node, key: &str, issues: &mut Vec<Issue>) -> &'a [Node] {
    let Some(node) = owner.get(key) else {
        return &[];
    };
    if !matches!(node.value, Value::List(_) | Value::Null) {
        let text = format!("mục {key} bị bỏ qua vì nó phải là một danh sách");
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
        let text = format!("mục {key} bị bỏ qua vì nó phải là một nhóm có tên");
        issues.push(Issue::new(node.at, text));
    }
    node.entries()
}

/// Chỉ có một phần tử nên người viết quên dấu gạch của danh sách.
pub(super) fn one_or_many(node: &Node) -> &[Node] {
    if node.is_map() {
        std::slice::from_ref(node)
    } else {
        node.list()
    }
}
