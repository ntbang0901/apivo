use s1post_core::Auth;
use s1post_model::{Collection, Node};
use s1post_runner::{MASK, Redactor};
use serde_json::{Map, Value};

use super::is_template;
use crate::domain::request::plan::Plan;

/// Xác thực của request và của mọi cấp chứa nó.
pub fn auths(plan: &Plan) -> Vec<&Auth> {
    fn find<'a>(nodes: &'a [Node], target: &str) -> Option<Vec<&'a Auth>> {
        nodes.iter().find_map(|node| match node {
            Node::Item(item) if item.id.as_deref() == Some(target) => {
                Some(item.request.auth.iter().collect())
            }
            Node::Item(_) => None,
            Node::Folder(folder) => {
                let mut found = find(&folder.nodes, target)?;
                found.extend(&folder.auth);
                Some(found)
            }
        })
    }
    let mut found = find(&plan.collection.nodes, &plan.target).unwrap_or_default();
    found.extend(&plan.collection.auth);
    found
}

/// Xác thực ở mọi nơi trong collection.
pub fn every_auth(collection: &Collection) -> Vec<&Auth> {
    fn gather<'a>(nodes: &'a [Node], found: &mut Vec<&'a Auth>) {
        for node in nodes {
            match node {
                Node::Item(item) => found.extend(&item.request.auth),
                Node::Folder(folder) => {
                    found.extend(&folder.auth);
                    gather(&folder.nodes, found);
                }
            }
        }
    }
    let mut found = collection.auth.iter().collect();
    gather(&collection.nodes, &mut found);
    found
}

fn is_secret_param(kind: &str, name: &str) -> bool {
    kind == "apikey" && name == "value" || Redactor::new().named(name, "x") == MASK
}

/// Tên của ô trong bảng `[{ name, value }]`, ví dụ tham số gửi kèm khi xin token OAuth.
fn row_name(row: &Map<String, Value>) -> Option<&str> {
    row.get("value")?;
    row.get("name").or_else(|| row.get("key"))?.as_str()
}

pub fn each_secret(kind: &str, name: &str, value: &Value, tell: &mut impl FnMut(&str)) {
    match value {
        Value::String(text) if is_secret_param(kind, name) && !is_template(text) => tell(text),
        Value::Array(rows) => rows
            .iter()
            .for_each(|row| each_secret(kind, name, row, tell)),
        Value::Object(row) => {
            let own = row_name(row);
            for (key, value) in row {
                let name = own.filter(|_| key == "value").unwrap_or(key);
                each_secret(kind, name, value, tell);
            }
        }
        _ => {}
    }
}

pub fn hide_param(kind: &str, name: &str, value: &mut Value) {
    match value {
        Value::String(text) => {
            if is_secret_param(kind, name) && !text.is_empty() && !is_template(text) {
                *text = MASK.to_owned();
            }
        }
        Value::Array(rows) => rows.iter_mut().for_each(|row| hide_param(kind, name, row)),
        Value::Object(row) => {
            let own = row_name(row).map(str::to_owned);
            for (key, value) in row {
                let name = own.as_deref().filter(|_| key == "value").unwrap_or(key);
                hide_param(kind, name, value);
            }
        }
        _ => {}
    }
}
