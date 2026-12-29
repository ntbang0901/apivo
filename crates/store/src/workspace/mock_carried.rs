//! Files next to `mock.yaml` without which a mock cannot run on another machine: code, and data the
//! code reads with `require`. When syncing they travel inside the mock's content, under [`KEY`].

use std::{collections::HashMap, fs, path::Path};

use serde_json::{Map, Value};

use super::{
    StoreError, disk, mock_files,
    shared::{is_plain_part, match_case, without_links},
};

pub(super) const KEY: &str = "files";

/// Name relative to the mock folder, separated by `/`. May come from the server.
fn is_carried(name: &str) -> bool {
    [".js", ".json", ".csv"]
        .iter()
        .any(|end| name.ends_with(end))
        && name
            .split('/')
            .all(|part| is_plain_part(part) && part.len() <= 255 && part != "node_modules")
}

/// Whether every name can exist next to the others: no file is also a folder, and no two names
/// differ only in letter case, because macOS and Windows disks treat those as one.
fn fit_together<'a>(names: impl Iterator<Item = &'a String>) -> bool {
    let mut taken: HashMap<String, (&str, bool)> = HashMap::new();
    names
        .flat_map(|name| {
            let folders = name.match_indices('/').map(|(at, _)| (&name[..at], true));
            folders.chain([(name.as_str(), false)])
        })
        .all(|here| *taken.entry(here.0.to_lowercase()).or_insert(here) == here)
}

fn relative(home: &Path, path: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = (path.strip_prefix(home).ok()?.iter())
        .map(|part| part.to_str())
        .collect();
    Some(parts?.join("/"))
}

/// Every file travelling with the mock at `home`. Files that are not UTF-8 text stay on this
/// machine.
pub(super) fn read(home: &Path) -> Map<String, Value> {
    let mut found: Vec<(String, String)> = mock_files::every_file(home)
        .into_iter()
        .filter_map(|path| {
            let name = relative(home, &path).filter(|name| is_carried(name))?;
            Some((name, fs::read_to_string(path).ok()?))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|(name, text)| (name, text.into()))
        .collect()
}

fn refused(name: &str) -> StoreError {
    StoreError::Refused(format!("could not write the file {name}"))
}

/// Every accompanying name lies inside the mock folder, is of a type that gets written, and can
/// exist next to the others.
pub fn carries_only_its_files(content: &Map<String, Value>) -> bool {
    content.get(KEY).is_none_or(|files| {
        files.as_object().is_some_and(|files| {
            fit_together(files.keys())
                && (files.iter()).all(|(name, text)| is_carried(name) && text.is_string())
        })
    })
}

/// Fails when a name leads outside the mock folder. Call before changing anything on disk.
pub(super) fn check(home: &Path, files: Option<&Value>) -> Result<(), StoreError> {
    let Some(files) = files else {
        return Ok(());
    };
    let files = files.as_object().ok_or_else(|| refused(KEY))?;
    for (name, text) in files {
        if !is_carried(name) || !text.is_string() || without_links(home, name).is_none() {
            return Err(refused(name));
        }
    }
    Ok(())
}

/// Makes the mock folder match `files`: writes what differs, removes what is no longer there.
pub(super) fn write(home: &Path, files: Option<&Value>) -> Result<(), StoreError> {
    check(home, files)?;
    let empty = Map::new();
    let after = files.and_then(Value::as_object).unwrap_or(&empty);
    // Before listing what is there: removing the old spelling of a name would remove the new file
    // on a disk that treats them as one.
    for name in after.keys() {
        match_case(home, name)?;
    }
    let before = read(home);
    for (name, text) in after {
        if before.get(name) == Some(text) {
            continue;
        }
        let path = home.join(name);
        if let Some(dir) = path.parent() {
            disk::make_dir(dir)?;
        }
        disk::write(&path, text.as_str().unwrap_or_default())?;
    }
    for name in before.keys().filter(|name| !after.contains_key(*name)) {
        let path = home.join(name);
        fs::remove_file(&path).map_err(disk::at(&path))?;
    }
    Ok(())
}
