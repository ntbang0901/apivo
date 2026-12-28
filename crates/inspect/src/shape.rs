//! The keys that actually exist in a content, to suggest them while the user writes a filter.

use std::collections::BTreeMap;

use crate::json::{self, Node, Value};

/// Path to the key names found there. `/items/*` is every element of the list `items`; `~` and `/` inside
/// names are written `~0` and `~1`.
pub type Shape = BTreeMap<String, Vec<String>>;

/// In a long list the first elements already show its shape.
const SAMPLE: usize = 200;
const MOST_NAMES: usize = 5000;

#[derive(Default)]
struct Names {
    shape: Shape,
    count: usize,
}

impl Names {
    fn is_full(&self) -> bool {
        self.count >= MOST_NAMES
    }

    fn add(&mut self, parent: &str, name: &str) {
        if self.is_full() {
            return;
        }
        let names = self.shape.entry(parent.to_owned()).or_default();
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
            self.count += 1;
        }
    }
}

fn below(parent: &str, name: &str) -> String {
    format!("{parent}/{}", name.replace('~', "~0").replace('/', "~1"))
}

pub fn of_json(text: &str) -> Shape {
    fn walk(node: &Node<'_>, path: &str, names: &mut Names) {
        if names.is_full() {
            return;
        }
        match &node.value {
            Value::Object(fields) => {
                for (name, value) in fields {
                    names.add(path, name);
                    walk(value, &below(path, name), names);
                }
            }
            Value::List(items) => {
                let path = format!("{path}/*");
                for item in items.iter().take(SAMPLE) {
                    walk(item, &path, names);
                }
            }
            _ => {}
        }
    }
    let mut names = Names::default();
    if let Ok(root) = json::parse(text) {
        walk(&root, "", &mut names);
    }
    names.shape
}
