//! Overlay own declarations on shared ones, and replace `<<parameter>>`.

use super::words;
use crate::read::{Node, Value};

/// `own` wins where both say something.
pub(super) fn over(own: Node, base: Node) -> Node {
    let at = own.at;
    match (own.value, base.value) {
        (Value::Map(mut entries), Value::Map(more)) => {
            for (key, node) in more {
                match entries.iter_mut().find(|(known, _)| *known == key) {
                    Some((_, known)) => *known = over(std::mem::take(known), node),
                    None => entries.push((key, node)),
                }
            }
            Node::new(at, Value::Map(entries))
        }
        (Value::List(mut items), Value::List(more)) => {
            let known: Vec<_> = items.iter().map(|item| item.to_json()).collect();
            items.extend(
                more.into_iter()
                    .filter(|item| !known.contains(&item.to_json())),
            );
            Node::new(at, Value::List(items))
        }
        (Value::Null, value) => Node::new(base.at, value),
        (value, _) => Node::new(at, value),
    }
}

/// A copy with every `<<name>>` replaced by its value. Names without a value are left and reported.
pub(super) fn fill(node: &Node, values: &[(String, Node)], missing: &mut Vec<String>) -> Node {
    match &node.value {
        Value::Text(text) if text.contains("<<") => {
            let inside = text
                .trim()
                .strip_prefix("<<")
                .and_then(|text| text.strip_suffix(">>"));
            let whole =
                inside.and_then(|name| values.iter().find(|(known, _)| known == name.trim()));
            match whole {
                Some((_, value)) => value.clone(),
                None => Node::text_at(node.at, &fill_text(text, values, missing)),
            }
        }
        Value::List(items) => {
            let items = items
                .iter()
                .map(|item| fill(item, values, missing))
                .collect();
            Node::new(node.at, Value::List(items))
        }
        Value::Map(entries) => {
            let entries = entries.iter().map(|(key, value)| {
                let key = fill_text(key, values, missing);
                (key.into(), fill(value, values, missing))
            });
            Node::new(node.at, Value::Map(entries.collect()))
        }
        _ => node.clone(),
    }
}

fn fill_text(text: &str, values: &[(String, Node)], missing: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("<<") {
        let Some((inside, after)) = after.split_once(">>") else {
            break;
        };
        out += before;
        let mut parts = inside.split('|').map(str::trim);
        let name = parts.next().unwrap_or_default();
        match values.iter().find(|(known, _)| known == name) {
            Some((_, value)) => {
                let text = value.plain().unwrap_or_default().to_owned();
                out += &parts.fold(text, |text, name| words::change(&text, name));
            }
            None => {
                if !missing.iter().any(|known| known == name) {
                    missing.push(name.to_owned());
                }
                out += &format!("<<{inside}>>");
            }
        }
        rest = after;
    }
    out + rest
}
