//! Các khóa có thật trong một nội dung, để gợi ý khi người dùng viết biểu thức lọc.

use std::collections::BTreeMap;

use crate::json::{self, Node, Value};

/// Đường dẫn tới tên các khóa ở đó. `/items/*` là mọi phần tử của danh sách `items`; `~` và `/` trong
/// tên được viết thành `~0` và `~1`.
pub type Shape = BTreeMap<String, Vec<String>>;

/// Danh sách dài thì các phần tử đầu đã đủ nói lên dáng của nó.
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
