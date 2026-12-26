//! Chọn request nào sẽ chạy và theo thứ tự nào. App và dòng lệnh dùng chung để cùng một cấu hình thì
//! chạy đúng như nhau.

use std::collections::HashSet;

use crate::{Doc, Kind, RunConfig, Tree, picked_by_tags};

/// Một request sẽ chạy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
    pub id: String,
    pub name: String,
    pub method: String,
    /// Tên collection rồi tới các folder, từ ngoài vào trong.
    pub path: Vec<String>,
    /// Chạy được cùng lúc với request đứng cạnh.
    pub beside: bool,
}

/// `wanted` là ID của những phần tử người dùng muốn chạy, kể cả chính `tree`.
pub fn picks(tree: &Tree, wanted: &HashSet<&str>, config: &RunConfig) -> Vec<Picked> {
    let mut found = Found::default();
    Level::top(wanted, config).walk(tree, &mut found);
    in_order(found.picks, &config.order)
}

/// Số mục mỗi loại nằm trong phạm vi chạy mà chưa chạy được cả bộ.
pub fn passed_over(tree: &Tree, wanted: &HashSet<&str>, config: &RunConfig) -> Vec<(Kind, usize)> {
    let mut found = Found::default();
    Level::top(wanted, config).walk(tree, &mut found);
    found.passed
}

#[derive(Default)]
struct Found {
    picks: Vec<Picked>,
    passed: Vec<(Kind, usize)>,
}

impl Found {
    fn pass(&mut self, kind: Kind) {
        match self.passed.iter_mut().find(|(passed, _)| *passed == kind) {
            Some((_, count)) => *count += 1,
            None => self.passed.push((kind, 1)),
        }
    }
}

/// Những gì một cấp truyền xuống cho cấp dưới.
struct Level<'a> {
    config: &'a RunConfig,
    wanted: &'a HashSet<&'a str>,
    tags: Vec<String>,
    path: Vec<String>,
    inside: bool,
    beside: bool,
}

impl<'a> Level<'a> {
    fn top(wanted: &'a HashSet<&'a str>, config: &'a RunConfig) -> Self {
        Self {
            config,
            wanted,
            tags: vec![],
            path: vec![],
            inside: false,
            beside: false,
        }
    }

    fn walk(&self, tree: &Tree, found: &mut Found) {
        let kind = tree.doc.kind();
        if matches!(kind, Kind::Environment | Kind::Dataset | Kind::Mock) {
            return;
        }
        let config = self.config;
        let tags = [&self.tags[..], tree.doc.tags()].concat();
        let inside = self.inside || self.wanted.contains(tree.id.as_str());
        let beside = self.beside
            || config.together.contains(&tree.id)
            || config.together_tags.iter().any(|tag| tags.contains(tag));
        if kind.is_item() {
            if inside && !config.skip.contains(&tree.id) && picked_by_tags(config, &tags) {
                if let Doc::Request(doc) = tree.doc.as_ref() {
                    found.picks.push(Picked {
                        id: tree.id.clone(),
                        name: doc.name.clone(),
                        method: doc.method.to_ascii_uppercase(),
                        path: self.path.clone(),
                        beside,
                    });
                } else {
                    found.pass(kind);
                }
            }
            return;
        }
        let level = Level {
            path: [&self.path[..], &[tree.doc.name().to_owned()]].concat(),
            tags,
            inside,
            beside,
            ..*self
        };
        tree.children
            .iter()
            .for_each(|child| level.walk(child, found));
    }
}

/// Request không có trong `order`, ví dụ mới thêm sau khi người dùng xếp, đứng ngay sau request vốn
/// đứng trước nó trong cây. `inOrder` của giao diện phải cho cùng kết quả.
fn in_order(picks: Vec<Picked>, order: &[String]) -> Vec<Picked> {
    let place = |id: &str| order.iter().position(|known| known == id);
    let mut keyed = vec![];
    let mut last = None;
    for (at, pick) in picks.into_iter().enumerate() {
        let own = place(&pick.id);
        last = own.or(last);
        // `None` đứng trước mọi số, nên request mới ở đầu cây vẫn ở đầu.
        keyed.push(((last, own.is_none(), at), pick));
    }
    keyed.sort_by_key(|(key, _)| *key);
    keyed.into_iter().map(|(_, pick)| pick).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picks(ids: &[&str]) -> Vec<Picked> {
        let pick = |id: &&str| Picked {
            id: (*id).to_owned(),
            name: String::new(),
            method: String::new(),
            path: vec![],
            beside: false,
        };
        ids.iter().map(pick).collect()
    }

    #[test]
    fn a_new_request_follows_its_neighbour() {
        for (tree, order, expected) in [
            (vec!["a", "b", "c"], vec![], vec!["a", "b", "c"]),
            (
                vec!["a", "b", "c"],
                vec!["c", "a", "b"],
                vec!["c", "a", "b"],
            ),
            (vec!["a", "x", "b"], vec!["b", "a"], vec!["b", "a", "x"]),
            (vec!["x", "a", "b"], vec!["b", "a"], vec!["x", "b", "a"]),
            (
                vec!["a", "x", "y", "b"],
                vec!["b", "a"],
                vec!["b", "a", "x", "y"],
            ),
            (vec!["a"], vec!["đã-xóa", "a"], vec!["a"]),
        ] {
            let order: Vec<String> = order.into_iter().map(str::to_owned).collect();
            let found = in_order(picks(&tree), &order);
            let ids: Vec<&str> = found.iter().map(|pick| pick.id.as_str()).collect();
            assert_eq!(ids, expected, "{tree:?} {order:?}");
        }
    }
}
