//! Fingerprints of what a specification gave a request.

use std::collections::HashMap;

use apivo_store::{BodyDoc, BodyKind, ExampleDoc, Field, RequestDoc};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::json::{self, Kind, Node};

pub(super) fn hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest[..4]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn hash_of(value: &impl serde::Serialize) -> String {
    hash(&serde_json::to_string(value).unwrap_or_default())
}

/// Rows by name; a name used again is numbered by the order it comes in.
pub(super) fn named(rows: &[Field]) -> Vec<(String, &Field)> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    rows.iter()
        .map(|row| {
            let count = seen.entry(&row.name).or_default();
            *count += 1;
            (numbered(&row.name, *count), row)
        })
        .collect()
}

/// Saved answers by status and name, since their IDs change when a request is moved.
pub(super) fn named_examples(all: &[ExampleDoc]) -> Vec<(String, &ExampleDoc)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    all.iter()
        .map(|one| {
            let name = format!("{} {}", one.response.status, one.name);
            let count = seen.entry(name.clone()).or_default();
            *count += 1;
            (numbered(&name, *count), one)
        })
        .collect()
}

fn numbered(name: &str, count: usize) -> String {
    match count {
        1 => name.to_owned(),
        _ => format!("{name}#{count}"),
    }
}

pub(super) fn url_print(doc: &RequestDoc) -> String {
    hash(&format!("{} {}", doc.method, doc.url))
}

pub(super) fn row_print(row: &Field) -> String {
    hash_of(&(&row.value, &row.description))
}

pub(super) fn required_print(row: &Field) -> &'static str {
    if row.enabled { "+" } else { "-" }
}

pub(super) fn example_print(one: &ExampleDoc) -> String {
    hash_of(&(&one.response, &one.request))
}

/// The names and kinds of a body, without its values.
pub(super) fn shape(body: &BodyDoc) -> String {
    let form: Vec<(&str, bool)> = body
        .form
        .iter()
        .map(|row| (&*row.name, row.enabled))
        .collect();
    let parts: Vec<(&str, bool)> = body
        .parts
        .iter()
        .map(|part| (&*part.name, part.enabled))
        .collect();
    hash_of(&(body.kind, form, parts))
}

pub(super) fn body_print(body: &BodyDoc) -> String {
    format!("{}:{}", shape(body), hash_of(body))
}

pub(super) fn key_print(node: &Node, text: &str) -> String {
    format!("{}{}", node.letter(), hash(&node.canonical(text)))
}

/// Every key of a JSON body with its type and value. Items of a list share the entry of the first.
fn keys(at: &str, node: &Node, text: &str, out: &mut Map<String, Value>) {
    if !at.is_empty() {
        out.insert(at.to_owned(), key_print(node, text).into());
    }
    match &node.kind {
        Kind::Object(members) => {
            for (name, _, _, value) in members {
                keys(&pointer(at, name), value, text, out);
            }
        }
        Kind::Array(items) => {
            if let Some(first) = items.first() {
                keys(&format!("{at}/*"), first, text, out);
            }
        }
        _ => {}
    }
}

pub(super) fn pointer(at: &str, name: &str) -> String {
    format!("{at}/{}", name.replace('~', "~0").replace('/', "~1"))
}

fn rows(all: &[Field]) -> Value {
    let marked = named(all).into_iter().map(|(name, row)| {
        (
            name,
            format!("{}{}", required_print(row), row_print(row)).into(),
        )
    });
    Value::Object(marked.collect())
}

/// `coarse` keeps one fingerprint for the whole body, for calls the API sends rather than receives:
/// they are many, large and rarely edited.
pub(super) fn mark(doc: &RequestDoc, coarse: bool) -> Map<String, Value> {
    let examples: Map<String, Value> = named_examples(&doc.examples)
        .into_iter()
        .map(|(name, one)| (name, example_print(one).into()))
        .collect();
    let mut mark = json!({
        "name": hash(&doc.name),
        "description": hash(&doc.description),
        "url": url_print(doc),
        "auth": hash_of(&doc.auth),
        "params": rows(&doc.params),
        "pathParams": rows(&doc.path_params),
        "headers": rows(&doc.headers),
        "body": body_print(&doc.body),
        "bodies": hash_of(&doc.saved_bodies),
        "examples": examples,
    });
    if !coarse
        && doc.body.kind == BodyKind::Json
        && let Some(root) = json::parse(&doc.body.text)
    {
        let mut all = Map::new();
        keys("", &root, &doc.body.text, &mut all);
        mark["keys"] = Value::Object(all);
    }
    match mark {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}
