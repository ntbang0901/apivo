//! Recognises each app's data in a directory and roughly counts what is inside.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde_json::Value;

use s1post_shared::import::files::read_up_to;

use super::{FoundPlace, LARGEST, system::System};

/// Enough to count a large collection without wandering over the whole disk.
const MOST_FILES: usize = 10_000;

fn modified(path: &Path) -> Option<u64> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    time.duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

fn place(
    system: &System,
    path: &Path,
    shown: &Path,
    requests: Option<usize>,
    changed: Option<u64>,
) -> FoundPlace {
    FoundPlace {
        path: path.display().to_string(),
        shown: system.shown(shown),
        requests,
        modified: changed,
    }
}

pub(super) fn insomnia(system: &System, root: &Path) -> Option<FoundPlace> {
    let workspaces = root.join("insomnia.Workspace.db");
    if !workspaces.is_file() {
        return None;
    }
    let requests = root.join("insomnia.Request.db");
    let count = read_up_to(&requests, LARGEST).ok().map(|bytes| {
        let mut alive = BTreeSet::new();
        for line in String::from_utf8_lossy(&bytes).lines() {
            let Ok(record) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let Some(id) = record["_id"].as_str() else {
                continue;
            };
            if record["$$deleted"] == Value::Bool(true) {
                alive.remove(id);
            } else {
                alive.insert(id.to_owned());
            }
        }
        alive.len()
    });
    let changed = modified(&requests).max(modified(&workspaces));
    Some(place(system, &workspaces, root, count, changed))
}

/// Requests in one Thunder Client JSON file: an array, or a `requests` entry.
fn thunder_requests(path: &Path) -> usize {
    let value: Option<Value> = read_up_to(path, LARGEST)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let list = value
        .as_ref()
        .map(|value| value.get("requests").unwrap_or(value));
    list.and_then(Value::as_array).map_or(0, Vec::len)
}

pub(super) fn thunder(system: &System, root: &Path) -> Option<FoundPlace> {
    let flat = ["thunderCollection.json", "thunderclient.json"].map(|name| root.join(name));
    let split: Vec<PathBuf> = fs::read_dir(root.join("collections"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .take(MOST_FILES)
        .collect();
    if split.is_empty() && !flat.iter().any(|file| file.is_file()) {
        return None;
    }
    let count = thunder_requests(&flat[1])
        + split
            .iter()
            .map(|path| thunder_requests(path))
            .sum::<usize>();
    let changed = flat
        .iter()
        .chain(&split)
        .filter_map(|path| modified(path))
        .max();
    Some(place(system, root, root, Some(count), changed))
}

fn is_collection(dir: &Path) -> bool {
    ["bruno.json", "opencollection.yml"]
        .iter()
        .any(|name| dir.join(name).is_file())
}

/// Request files in one Bruno collection.
fn bruno_requests(dir: &Path) -> usize {
    let mut waiting = vec![dir.to_owned()];
    let (mut seen, mut count) = (0, 0);
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > MOST_FILES {
                return count;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !name.starts_with('.')
                    && !["node_modules", "environments"].contains(&name.as_str())
                {
                    waiting.push(entry.path());
                }
            } else if [".bru", ".yml"].iter().any(|end| name.ends_with(end))
                && ![
                    "collection.bru",
                    "folder.bru",
                    "folder.yml",
                    "opencollection.yml",
                ]
                .contains(&name.as_str())
            {
                count += 1;
            }
        }
    }
    count
}

/// Bruno keeps collections where the user chose, and records the places opened.
pub(super) fn bruno(system: &System, root: &Path) -> Vec<FoundPlace> {
    let preferences: Value = read_up_to(&root.join("preferences.json"), LARGEST)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let paths = |value: &Value| {
        let list = value.as_array().into_iter().flatten();
        list.filter_map(Value::as_str)
            .map(PathBuf::from)
            .collect::<Vec<_>>()
    };
    let mut candidates = paths(&preferences["lastOpenedCollections"]);
    let mut workspaces = paths(&preferences["workspaces"]["lastOpenedWorkspaces"]);
    workspaces.push(root.join("default-workspace"));
    for workspace in workspaces {
        let listed = fs::read_to_string(workspace.join("workspace.yml")).unwrap_or_default();
        candidates.extend(listed.lines().filter_map(|line| {
            let path = line
                .trim_start()
                .trim_start_matches("- ")
                .strip_prefix("path:")?;
            Some(workspace.join(path.trim().trim_matches(['"', '\''])))
        }));
        let inside = fs::read_dir(workspace.join("collections"));
        candidates.extend(
            inside
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path()),
        );
    }
    let mut seen = BTreeSet::new();
    candidates
        .into_iter()
        .filter(|dir| is_collection(dir))
        .filter(|dir| seen.insert(fs::canonicalize(dir).unwrap_or_else(|_| dir.clone())))
        .map(|dir| {
            let changed = modified(&dir);
            place(system, &dir, &dir, Some(bruno_requests(&dir)), changed)
        })
        .collect()
}
