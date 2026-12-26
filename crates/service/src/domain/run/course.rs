//! Chọn request nào sẽ chạy, theo thứ tự nào, từ những gì người dùng bấm.

use std::collections::HashSet;

use s1post_store::{Doc, RequestDoc, RunConfig, StoreError, Tree, Workspace, picked_by_tags};

use super::result::RunItemInfo;
use crate::{domain::request::Layers, values::Layer};

/// Phần của một lần chạy nằm trong một collection. Các phần chạy nối đuôi nhau.
pub(super) struct Leg {
    pub tree: Tree,
    pub layers: Layers,
    pub picks: Vec<Picked>,
}

/// Một request sẽ chạy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Picked {
    pub id: String,
    pub info: RunItemInfo,
    /// Chạy được cùng lúc với request đứng cạnh.
    pub beside: bool,
}

pub(super) struct Course {
    pub legs: Vec<Leg>,
    /// Tên của những thứ được chọn.
    pub names: Vec<String>,
    pub environment_name: String,
}

impl Course {
    pub fn read(
        files: &Workspace,
        targets: &[String],
        config: &RunConfig,
        environment: Option<&str>,
    ) -> Result<Self, StoreError> {
        let mut names = vec![];
        let mut roots: Vec<String> = vec![];
        for id in targets {
            let line = files.lineage(id);
            // Bị xóa ở nơi khác rồi thì bỏ qua, phần còn lại vẫn chạy được.
            let (Some(own), Some(root)) = (line.first(), line.last()) else {
                continue;
            };
            if !matches!(root.doc.as_ref(), Doc::Collection(_) | Doc::Request(_)) {
                continue;
            }
            names.push(own.doc.name().to_owned());
            if !roots.contains(&root.id) {
                roots.push(root.id.clone());
            }
        }
        let environment_name = match environment {
            Some(id) => files.get(id)?.doc.name().to_owned(),
            None => String::new(),
        };
        let wanted: HashSet<&str> = targets.iter().map(String::as_str).collect();
        let mut legs = vec![];
        for root in &roots {
            let tree = files.tree(root)?;
            let mut picks = vec![];
            let level = Level {
                config,
                wanted: &wanted,
                tags: vec![],
                path: vec![],
                inside: false,
                beside: false,
            };
            level.walk(&tree, &mut picks);
            let picks = in_order(picks, &config.order);
            if picks.is_empty() {
                continue;
            }
            legs.push(Leg {
                layers: Layers {
                    environments: environment
                        .map(|id| Layer::environments(files, id))
                        .unwrap_or_default(),
                    collection: Layer::read(files, root),
                    globals: Layer::globals(files),
                },
                tree,
                picks,
            });
        }
        Ok(Self {
            legs,
            names,
            environment_name,
        })
    }
}

impl Leg {
    pub fn docs(&self) -> Vec<&RequestDoc> {
        fn gather<'a>(tree: &'a Tree, found: &mut Vec<&'a RequestDoc>) {
            if let Doc::Request(doc) = tree.doc.as_ref() {
                found.push(doc);
            }
            tree.children.iter().for_each(|child| gather(child, found));
        }
        let mut found = vec![];
        gather(&self.tree, &mut found);
        found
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

impl Level<'_> {
    fn walk(&self, tree: &Tree, found: &mut Vec<Picked>) {
        let tags = match tree.doc.as_ref() {
            Doc::Collection(doc) => &doc.tags,
            Doc::Folder(doc) => &doc.tags,
            Doc::Request(doc) => &doc.tags,
            Doc::Environment(_) => return,
        };
        let config = self.config;
        let tags = [&self.tags[..], tags].concat();
        let inside = self.inside || self.wanted.contains(tree.id.as_str());
        let beside = self.beside
            || config.together.contains(&tree.id)
            || config.together_tags.iter().any(|tag| tags.contains(tag));
        if let Doc::Request(doc) = tree.doc.as_ref() {
            if inside && !config.skip.contains(&tree.id) && picked_by_tags(config, &tags) {
                found.push(Picked {
                    id: tree.id.clone(),
                    info: RunItemInfo {
                        id: Some(tree.id.clone()),
                        name: doc.name.clone(),
                        method: doc.method.to_ascii_uppercase(),
                        path: self.path.clone(),
                    },
                    beside,
                });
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
/// đứng trước nó trong cây. `order.ts` của giao diện phải cho cùng kết quả.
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
            info: RunItemInfo::default(),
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
