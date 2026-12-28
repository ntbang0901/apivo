//! The newer Postman collection format: a folder with one YAML file per request.
//!
//! Converted to the v2.1 shape and read like a v2.1 file, so the two paths cannot disagree.

mod request;

use s1post_model::Collection;
use s1post_store::{Doc, collection_from_model};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

use super::{review, tokens, unreadable};
use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
    yaml::{self, top_value},
};
use request::{auth, events, request, rows};

const RESOURCES: &str = ".resources/";

pub struct FolderCollection;

impl Format for FolderCollection {
    fn id(&self) -> &'static str {
        "postman-folder"
    }

    fn name(&self) -> &'static str {
        "Postman YAML"
    }

    fn recognizes(&self, source: &Source) -> bool {
        let Some(stem) = stem(source.name) else {
            return false;
        };
        let kind = top_value(&source.head(), "$kind").map(str::to_owned);
        match kind.as_deref() {
            Some("collection") => stem == "definition",
            Some(kind) => stem.ends_with(".request") && kind.ends_with("-request"),
            None => false,
        }
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut bundle = Bundle::default();
        let file: Value = yaml::parse(source.bytes)?;
        if stem(source.name) != Some("definition") {
            let name = request_name(source.name).unwrap_or_default();
            let item = request(name, &file, &[], &mut bundle.notes);
            let model = json!({ "info": { "name": "" }, "item": item });
            let model = Collection::from_value(&model).map_err(unreadable)?;
            review::review(&model, &mut bundle);
            let tree = collection_from_model(&model);
            bundle
                .requests
                .extend(tree.children.iter().filter_map(|child| match &*child.doc {
                    Doc::Request(doc) => Some((**doc).clone()),
                    _ => None,
                }));
            return Ok(bundle);
        }
        let mut dir = Dir::default();
        for path in beside.list() {
            dir.place(&path, &path);
        }
        let mut map = group(&file, &mut bundle);
        let mut info = Map::new();
        for (from, to) in [
            ("id", "_postman_id"),
            ("name", "name"),
            ("description", "description"),
        ] {
            if let Some(value) = map.shift_remove(from) {
                info.insert(to.into(), value);
            }
        }
        map.insert("info".into(), info.into());
        map.insert("variable".into(), variables(&file, &mut bundle).into());
        map.insert("item".into(), dir.items("", beside, &mut bundle).into());
        let mut model = Collection::from_value(&map.into()).map_err(unreadable)?;
        tokens::hide(&mut model, beside, &mut bundle);
        review::review(&model, &mut bundle);
        bundle.collections.push(collection_from_model(&model));
        Ok(bundle)
    }
}

fn stem(name: &str) -> Option<&str> {
    name.strip_suffix(".yaml")
        .or_else(|| name.strip_suffix(".yml"))
}

fn request_name(file: &str) -> Option<&str> {
    stem(file)?.strip_suffix(".request")
}

/// Full paths of the files, ordered by folder.
#[derive(Default)]
struct Dir {
    definition: Option<String>,
    requests: BTreeMap<String, String>,
    /// By the name of the request that has those examples.
    examples: BTreeMap<String, Vec<String>>,
    dirs: BTreeMap<String, Dir>,
}

impl Dir {
    fn place(&mut self, rest: &str, full: &str) {
        if let Some(inside) = rest.strip_prefix(RESOURCES) {
            if stem(inside) == Some("definition") {
                self.definition = Some(full.to_owned());
            } else if let Some((owner, file)) = inside.split_once(".resources/examples/")
                && stem(file).is_some_and(|name| name.ends_with(".example"))
            {
                self.examples
                    .entry(owner.to_owned())
                    .or_default()
                    .push(full.to_owned());
            }
        } else if let Some((dir, rest)) = rest.split_once('/') {
            if !dir.starts_with('.') {
                self.dirs
                    .entry(dir.to_owned())
                    .or_default()
                    .place(rest, full);
            }
        } else if let Some(name) = request_name(rest) {
            self.requests.insert(name.to_owned(), full.to_owned());
        }
    }

    fn items(&self, parent: &str, beside: &dyn Beside, bundle: &mut Bundle) -> Vec<Value> {
        let mut found: Vec<(f64, Value)> = vec![];
        for (name, path) in &self.requests {
            let Some(file) = open(path, beside, bundle) else {
                continue;
            };
            let examples = self.examples.get(name).into_iter().flatten();
            let examples: Vec<Value> = examples
                .filter_map(|path| {
                    let mut example = open(path, beside, bundle)?;
                    let file = path.rsplit('/').next().and_then(stem)?;
                    if let Some(map) = example.as_object_mut() {
                        let name = file.strip_suffix(".example").unwrap_or(file);
                        map.entry("name").or_insert_with(|| name.into());
                    }
                    Some(example)
                })
                .collect();
            let from = bundle.notes.len();
            let item = request(name, &file, &examples, &mut bundle.notes);
            for note in &mut bundle.notes[from..] {
                note.place = format!("{parent}{}", note.place);
            }
            found.extend(item.map(|item| (order(&file), item)));
        }
        for (name, dir) in &self.dirs {
            // A directory without requests, such as one holding only docs, does not become a folder.
            if dir.is_empty() {
                continue;
            }
            let file = dir
                .definition
                .as_ref()
                .and_then(|path| open(path, beside, bundle));
            let file = file.unwrap_or_default();
            let mut map = group(&file, bundle);
            map.entry("name").or_insert_with(|| name.clone().into());
            let shown = map["name"].as_str().unwrap_or(name).to_owned();
            map.insert(
                "item".into(),
                dir.items(&format!("{parent}{shown} / "), beside, bundle)
                    .into(),
            );
            found.push((order(&file), map.into()));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, item)| item).collect()
    }

    fn is_empty(&self) -> bool {
        self.definition.is_none()
            && self.requests.is_empty()
            && self.dirs.values().all(Self::is_empty)
    }
}

fn open(path: &str, beside: &dyn Beside, bundle: &mut Bundle) -> Option<Value> {
    let file = beside
        .read(path)
        .map_err(|error| Unreadable::new(error.to_string()))
        .and_then(|bytes| yaml::parse(&bytes));
    file.map_err(|error: Unreadable| {
        let line = error
            .at
            .map(|(line, _)| format!(" (line {line})"))
            .unwrap_or_default();
        bundle.note(path, format!("skipped: {error}{line}"));
    })
    .ok()
}

fn order(file: &Value) -> f64 {
    file.get("order")
        .and_then(Value::as_f64)
        .unwrap_or(f64::MAX)
}

/// The shared part of collections and folders.
fn group(file: &Value, bundle: &mut Bundle) -> Map<String, Value> {
    let mut map = Map::new();
    for key in ["id", "name", "description"] {
        if let Some(value) = file.get(key) {
            map.insert(key.into(), value.clone());
        }
    }
    let name = file.get("name").and_then(Value::as_str).unwrap_or_default();
    map.insert("event".into(), events(file, name, &mut bundle.notes).into());
    map.insert("auth".into(), auth(file, name, &mut bundle.notes));
    map
}

fn variables(file: &Value, bundle: &mut Bundle) -> Vec<Value> {
    let mut variables = rows(file.get("variables"));
    for variable in &mut variables {
        let Some(map) = variable.as_object_mut() else {
            continue;
        };
        if map.shift_remove("secret") == Some(true.into()) {
            map.insert("type".into(), "secret".into());
        }
        if map.shift_remove("source").is_some()
            || (map.contains_key("type") && !map.contains_key("value"))
        {
            let name = map
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            bundle.note(
                name,
                "secret variables have no value in the file. Enter the values after adding it here",
            );
        }
    }
    variables
}
