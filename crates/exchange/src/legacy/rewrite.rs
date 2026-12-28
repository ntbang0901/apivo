//! Edit text everywhere in a collection: input fields, bodies, examples, descriptions and scripts.

use std::sync::Arc;

use s1post_store::{Doc, Tree};
use serde_json::Value;

/// The new version of a piece of text, `None` when nothing needs changing.
pub type Change<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Collection variables are left alone, since they hold the very values being replaced elsewhere.
pub fn rewrite(tree: &mut Tree, text: Change, script: Change) {
    let changed = match tree.doc.as_ref() {
        Doc::Request(doc) => changed(&**doc, text, script).map(|doc| Doc::Request(Box::new(doc))),
        Doc::WebSocket(doc) => {
            changed(&**doc, text, script).map(|doc| Doc::WebSocket(Box::new(doc)))
        }
        Doc::Grpc(doc) => changed(&**doc, text, script).map(|doc| Doc::Grpc(Box::new(doc))),
        Doc::Folder(doc) => changed(doc, text, script).map(Doc::Folder),
        Doc::Collection(doc) => changed(doc, text, script).map(Doc::Collection),
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => None,
    };
    if let Some(doc) = changed {
        tree.doc = Arc::new(doc);
    }
    for child in &mut tree.children {
        rewrite(child, text, script);
    }
}

fn changed<T: serde::Serialize + serde::de::DeserializeOwned>(
    doc: &T,
    text: Change,
    script: Change,
) -> Option<T> {
    let mut value = serde_json::to_value(doc).ok()?;
    if !walk(&mut value, text, script) {
        return None;
    }
    serde_json::from_value(value).ok()
}

fn walk(value: &mut Value, text: Change, script: Change) -> bool {
    let replace = |old: &mut String, change: Change| match change(old) {
        Some(new) => {
            *old = new;
            true
        }
        None => false,
    };
    let mut is_changed = false;
    match value {
        Value::String(old) => is_changed = replace(old, text),
        Value::Array(items) => {
            for item in items {
                is_changed |= walk(item, text, script);
            }
        }
        Value::Object(map) => {
            for (key, value) in map {
                match (key.as_str(), value) {
                    ("variables", Value::Array(_)) => {}
                    ("scripts", Value::Object(scripts)) => {
                        for code in scripts.values_mut() {
                            if let Value::String(old) = code {
                                is_changed |= replace(old, script);
                            }
                        }
                    }
                    (_, value) => is_changed |= walk(value, text, script),
                }
            }
        }
        _ => {}
    }
    is_changed
}
