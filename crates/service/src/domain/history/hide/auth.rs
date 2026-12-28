use s1post_core::Auth;
use s1post_model::{Collection, Node};
use s1post_runner::MASK;
use s1post_shared::secrets::{is_secret_param, is_template, row_name};
use serde_json::Value;

use crate::domain::request::plan::Plan;

/// Auth of the request and of every level containing it.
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

/// Auth everywhere in the collection.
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
