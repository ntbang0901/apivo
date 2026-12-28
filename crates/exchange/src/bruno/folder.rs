//! Walk the folder of a collection and arrange it into one OpenCollection document.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{bru, shape};
use crate::{Beside, Bundle, foreign::field_of, text::decode, yaml};

#[derive(Default)]
struct Dir {
    group: Option<Value>,
    requests: Vec<Value>,
    dirs: BTreeMap<String, Dir>,
}

impl Dir {
    fn at(&mut self, path: &str) -> &mut Dir {
        path.split('/')
            .filter(|part| !part.is_empty())
            .fold(self, |dir, part| {
                dir.dirs.entry(part.to_owned()).or_default()
            })
    }

    /// Folders come before requests, each kind by `seq` then name, just like Bruno's sidebar.
    fn items(self) -> Vec<Value> {
        let order = |a: &Value, b: &Value| {
            let seq = |value: &Value| value["info"]["seq"].as_f64().unwrap_or(f64::MAX);
            let name = |value: &Value| field_of(&value["info"], "name");
            seq(a)
                .total_cmp(&seq(b))
                .then_with(|| name(a).cmp(&name(b)))
        };
        let mut folders: Vec<Value> = self
            .dirs
            .into_iter()
            .map(|(name, dir)| {
                let mut folder = object(dir.group.clone().unwrap_or_default());
                set_missing_name(&mut folder, name);
                let items = dir.items();
                folder["items"] = items.into();
                folder
            })
            // A folder holding only attachments or data is not a folder of the collection.
            .filter(|folder| {
                !folder["items"].as_array().is_some_and(Vec::is_empty)
                    || folder.get("request").is_some()
            })
            .collect();
        folders.sort_by(order);
        let mut requests = self.requests;
        requests.sort_by(order);
        folders.extend(requests);
        folders
    }
}

/// Assigning into a `Value` that is not an object makes `serde_json` crash the whole app.
fn object(value: Value) -> Value {
    match value {
        Value::Object(_) => value,
        _ => json!({}),
    }
}

/// Set `info.name` on items without a name.
fn set_missing_name(document: &mut Value, name: String) {
    if field_of(&document["info"], "name").is_empty() {
        document["info"] = object(document["info"].take());
        document["info"]["name"] = name.into();
    }
}

fn skipped(path: &str) -> bool {
    path.split('/')
        .any(|part| part == "node_modules" || part.starts_with('.'))
}

/// File name without extension, `None` when the extension is not in `endings`.
fn stem<'a>(path: &'a str, endings: &[&str]) -> Option<&'a str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    endings.iter().find_map(|end| name.strip_suffix(end))
}

fn read(path: &str, beside: &dyn Beside, bundle: &mut Bundle) -> Option<Vec<u8>> {
    match beside.read(path) {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            bundle.note(path, format!("could not read the file: {error}"));
            None
        }
    }
}

/// A folder of `.bru` files.
pub(super) fn bru(name: &str, beside: &dyn Beside, bundle: &mut Bundle) -> Value {
    let mut root = Dir::default();
    let mut top = json!({});
    let mut environments = vec![];
    for path in beside.list() {
        let Some(stem) = stem(&path, &[".bru"]).filter(|_| !skipped(&path)) else {
            continue;
        };
        let Some(bytes) = read(&path, beside, bundle) else {
            continue;
        };
        let blocks = match bru::parse(&decode(&bytes)) {
            Ok(blocks) => blocks,
            Err(error) => {
                let line = error.at.map_or(0, |(line, _)| line);
                bundle.note(
                    &path,
                    format!("{} (line {line}), so this file was skipped", error.message),
                );
                continue;
            }
        };
        let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        match (dir, stem) {
            ("environments", stem) => environments.push(shape::environment(stem, &blocks)),
            ("", "collection") => top = shape::group(&blocks),
            (dir, "folder") => root.at(dir).group = Some(shape::group(&blocks)),
            (dir, stem) => {
                let mut request = shape::request(&blocks);
                set_missing_name(&mut request, stem.into());
                root.at(dir).requests.push(request);
            }
        }
    }
    top["info"] = json!({ "name": name });
    top["items"] = root.items().into();
    top["environments"] = environments.into();
    top
}

/// An OpenCollection folder: add `items` and `environments` to `opencollection.yml`.
pub(super) fn yaml(top: &mut Value, beside: &dyn Beside, bundle: &mut Bundle) {
    let mut root = Dir::default();
    let mut environments = vec![];
    for path in beside.list() {
        let Some(stem) = stem(&path, &[".yml", ".yaml"]).filter(|_| !skipped(&path)) else {
            continue;
        };
        let Some(bytes) = read(&path, beside, bundle) else {
            continue;
        };
        let document: Value = match yaml::parse(&bytes) {
            Ok(document) => document,
            Err(error) => {
                let line = error.at.map_or(0, |(line, _)| line);
                bundle.note(
                    &path,
                    format!("{} (line {line}), so this file was skipped", error.message),
                );
                continue;
            }
        };
        let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        match (dir, stem) {
            ("", "opencollection") => {}
            ("environments", stem) => {
                let mut environment = object(document);
                if field_of(&environment, "name").is_empty() {
                    environment["name"] = stem.into();
                }
                environments.push(environment);
            }
            (dir, "folder") => root.at(dir).group = Some(document),
            (dir, stem) => {
                let is_request = ["http", "graphql", "grpc", "websocket"]
                    .iter()
                    .any(|key| document.get(key).is_some());
                if !is_request {
                    continue;
                }
                let mut request = document;
                set_missing_name(&mut request, stem.into());
                root.at(dir).requests.push(request);
            }
        }
    }
    top["items"] = root.items().into();
    top["environments"] = environments.into();
}
