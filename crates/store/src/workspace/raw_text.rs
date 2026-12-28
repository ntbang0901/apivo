//! Converting between the YAML text in a file and the content machines exchange.

use std::{fs, path::Path};

use serde_json::{Map, Value};

use super::{
    Content, StoreError, comments,
    disk::{self, Flush},
};
use crate::{Kind, doc::vault_reference};

pub(super) fn kind_name(kind: Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub(super) fn kind_of_content(content: &Content) -> Result<Kind, StoreError> {
    let kind = content.get("kind").cloned().unwrap_or_default();
    serde_json::from_value(kind).map_err(|_| {
        StoreError::Refused("this version of the app cannot open that kind of item".into())
    })
}

pub(super) fn name_in(content: &Content) -> &str {
    content
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub(super) fn read_or_empty(path: &Path) -> Result<Vec<u8>, StoreError> {
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(error) => Err(disk::at(path)(error)),
    }
}

/// Reads the file of item `id`, which the last tree read saw on disk. A file that has just vanished
/// is not an empty item: sync treating it that way would delete the team's text.
pub(super) fn read_seen(path: &Path, id: &str) -> Result<Vec<u8>, StoreError> {
    fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => StoreError::Conflict { id: id.to_owned() },
        _ => disk::at(path)(error),
    })
}

pub(super) fn parse_map(bytes: &[u8]) -> Option<Content> {
    serde_saphyr::from_str(std::str::from_utf8(bytes).ok()?).ok()
}

pub(super) fn written_id(bytes: &[u8]) -> Option<String> {
    let id = parse_map(bytes)?.remove("id")?;
    id.as_str().map(str::to_owned)
}

pub(super) fn normalized(kind: Kind, mut map: Content) -> Content {
    for key in ["kind", "id", "order"] {
        map.shift_remove(key);
    }
    let mut content = Map::from_iter([("kind".to_owned(), kind_name(kind).into())]);
    content.extend(map);
    for variable in secret_variables(&mut content) {
        if variable
            .get("value")
            .is_some_and(|value| vault_reference(value).is_none())
        {
            variable.shift_remove("value");
        }
    }
    content
}

fn secret_variables(content: &mut Content) -> impl Iterator<Item = &mut Content> {
    let list = content.get_mut("variables").and_then(Value::as_array_mut);
    list.into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
        .filter(|variable| {
            !matches!(
                variable.get("secret"),
                None | Some(Value::Null | Value::Bool(false))
            )
        })
}

/// The new file text. Secret values typed into the old file that the sender stripped are kept.
pub(super) fn compose(
    id: &str,
    order: i64,
    content: &Content,
    old: Option<&str>,
) -> Result<String, StoreError> {
    let mut rest = content.clone();
    if let Some(mut before) = old.and_then(|old| parse_map(old.as_bytes())) {
        let kept: Vec<(Value, Value)> = secret_variables(&mut before)
            .filter_map(|variable| {
                Some((
                    variable.get("name")?.clone(),
                    variable.get("value")?.clone(),
                ))
            })
            .collect();
        for variable in secret_variables(&mut rest) {
            let value = kept
                .iter()
                .find(|(name, _)| variable.get("name") == Some(name));
            if let Some((_, value)) = value
                && variable.get("value").is_none()
            {
                variable.insert("value".into(), value.clone());
            }
        }
    }
    let mut map = Map::new();
    for key in ["kind", "name"] {
        if let Some(value) = rest.shift_remove(key) {
            map.insert(key.into(), value);
        }
        if key == "kind" {
            map.insert("id".into(), id.into());
        }
    }
    map.insert("order".into(), order.into());
    rest.shift_remove("id");
    rest.shift_remove("order");
    map.extend(rest);
    let text = disk::to_yaml(&map)?;
    Ok(match old {
        Some(old) if map.get("kind").and_then(Value::as_str) == Some("dataset") => {
            comments::carry(old, &text)
        }
        _ => text,
    })
}

/// Sets `key: value` at the top level without touching the rest. `None` when the file is written in
/// a way that cannot be edited line by line.
pub(super) fn with_line(text: &str, key: &str, value: &str) -> Option<String> {
    let line = format!("{key}: {value}");
    let is_key = |one: &str| {
        one.strip_prefix(key)
            .is_some_and(|rest| rest.starts_with(':'))
    };
    let mut lines: Vec<&str> = text.lines().collect();
    match lines.iter().position(|one| is_key(one)) {
        Some(at) => lines[at] = &line,
        None => {
            let kind = lines.iter().position(|one| one.starts_with("kind:"));
            // The file's opening comment stays first.
            let head = lines
                .iter()
                .position(|one| !one.starts_with('#') && *one != "---");
            lines.insert(kind.map_or(head.unwrap_or(0), |at| at + 1), &line);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    let map = parse_map(out.as_bytes())?;
    let found = map.get(key)?;
    let number = found.as_i64().is_some() && found.as_i64() == value.parse().ok();
    (number || found.as_str() == Some(value)).then_some(out)
}

pub(super) fn put_text(path: &Path, text: &str) -> Result<(), StoreError> {
    put_bytes(path, text.as_bytes())
}

pub(super) fn put_bytes(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let draft = disk::prepare_bytes(path, bytes, Flush::Later)?;
    fs::rename(&draft, path).map_err(|source| {
        let _ = fs::remove_file(&draft);
        disk::at(path)(source)
    })
}
