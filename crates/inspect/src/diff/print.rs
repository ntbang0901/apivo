use std::borrow::Cow;

use super::tree::Item;
use crate::{
    DEEPEST_INDENT,
    guard::tick,
    json::{Node, Value},
};

/// The wrapped text of one tree.
#[derive(Default)]
pub(super) struct Shown {
    pub text: String,
    /// The line of each element, looked up by `Item::id`, counted from 1.
    pub lines: Vec<usize>,
    pub skipped: Vec<(usize, usize)>,
    line: usize,
}

pub(super) fn print(item: &Item<'_>) -> Shown {
    let mut shown = Shown {
        line: 1,
        ..Shown::default()
    };
    shown.item(item, 0);
    shown
}

impl Shown {
    fn item(&mut self, item: &Item<'_>, depth: usize) {
        tick();
        if self.lines.len() <= item.id {
            self.lines.resize(item.id + 1, 0);
        }
        let start = self.line;
        self.lines[item.id] = start;
        let (open, close) = match item.node.value {
            Value::List(_) => ('[', ']'),
            Value::Object(_) => ('{', '}'),
            _ => {
                let text = scalar(item.node);
                self.line += text.matches('\n').count();
                self.text.push_str(&text);
                return self.skip(item, start);
            }
        };
        self.text.push(open);
        for (index, child) in item.children.iter().enumerate() {
            if index > 0 {
                self.text.push(',');
            }
            self.break_line(depth + 1);
            if let Some(name) = child.name() {
                self.text.push_str(&quoted(name));
                self.text.push_str(": ");
            }
            self.item(child, depth + 1);
        }
        if !item.children.is_empty() {
            self.break_line(depth);
        }
        self.text.push(close);
        self.skip(item, start);
    }

    fn skip(&mut self, item: &Item<'_>, start: usize) {
        if item.is_ignored {
            self.skipped.push((start, self.line));
        }
    }

    fn break_line(&mut self, depth: usize) {
        self.text.push('\n');
        self.line += 1;
        for _ in 0..depth.min(DEEPEST_INDENT) {
            self.text.push_str("  ");
        }
    }
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// `\u00e9` and `é` are one character, so they are written the same.
fn scalar<'a>(node: &'a Node<'a>) -> Cow<'a, str> {
    if let Value::Text(_) = node.value
        && node.raw.contains('\\')
        && let Ok(text) = serde_json::from_str::<String>(node.raw)
    {
        return Cow::Owned(quoted(&text));
    }
    Cow::Borrowed(node.raw)
}

const SHORT: usize = 200;

/// A value written on one line, cut when too long.
pub(super) fn short(node: &Node<'_>) -> String {
    let mut text = String::new();
    compact(node, &mut text);
    cut(&text)
}

pub(super) fn cut(text: &str) -> String {
    match text.char_indices().nth(SHORT) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

fn compact(node: &Node<'_>, out: &mut String) {
    // A character is at most four bytes, so by here there is surely more than enough.
    if out.len() > SHORT * 4 {
        return;
    }
    match &node.value {
        Value::List(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate().take(SHORT) {
                if index > 0 {
                    out.push(',');
                }
                compact(item, out);
            }
            out.push(']');
        }
        Value::Object(fields) => {
            out.push('{');
            for (index, (name, value)) in fields.iter().enumerate().take(SHORT) {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&quoted(name));
                out.push(':');
                compact(value, out);
            }
            out.push('}');
        }
        _ => out.push_str(&scalar(node)),
    }
}
