//! Read real collections, export them and read them again: both reads must give the same tree, and exporting again must
//! give the same bytes.

use std::collections::BTreeMap;

use s1post_store::{Doc, Tree};
use serde_json::Value;

use super::Collections;
use crate::{
    Chosen,
    testing::{format_of, read},
    write::{Export, OutFile, Writer},
};

/// Run with `S1POST_REAL_COLLECTIONS=<dir>`, each collection at `<dir>/*/collection.json`.
/// With `S1POST_EXPORT_OUT=<dir>` the exported files are kept for checking with other tools.
#[test]
fn real_collections_come_back_the_same_after_export() {
    let Ok(folder) = std::env::var("S1POST_REAL_COLLECTIONS") else {
        return;
    };
    let kept = std::env::var("S1POST_EXPORT_OUT").ok();
    let mut count = 0;
    let mut wrong = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(bytes) = std::fs::read(folder.join("collection.json")) else {
            continue;
        };
        // The download folder also holds a few files that are not collections.
        if format_of("collection.json", &bytes).is_none() {
            continue;
        }
        let Ok(first) = read("collection.json", &bytes) else {
            continue;
        };
        count += 1;
        let written = export(&first.collections);
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        if let Some(kept) = &kept {
            std::fs::write(format!("{kept}/{name}.json"), &written[0].bytes).unwrap();
        }
        let second = match read(&written[0].path, &written[0].bytes) {
            Ok(second) => second,
            Err(error) => {
                wrong.insert(name, format!("could not read it back: {error}"));
                continue;
            }
        };
        if let Some(difference) = difference(&first.collections[0], &second.collections[0]) {
            wrong.insert(name, difference);
        } else if export(&second.collections) != written {
            wrong.insert(name, "the second export differs".to_owned());
        }
    }
    println!("exported {count} collections");
    assert!(count > 0);
    assert!(
        wrong.is_empty(),
        "{} collections differ: {wrong:#?}",
        wrong.len()
    );
}

fn export(collections: &[Tree]) -> Vec<OutFile> {
    let export = Export {
        collections: collections.to_vec(),
        ..Export::default()
    };
    let none = serde_json::Map::new();
    let options = Chosen::new(Collections.options(), &none);
    Collections.write(&export, &options).unwrap().files
}

/// Two deliberate changes: `{{vault:…}}` becomes a plain variable since Postman cannot read the s1post vault,
/// and a URL with an extra `/` after the scheme is rewritten correctly.
fn expected(doc: &Doc) -> Value {
    let mut value = serde_json::to_value(doc).unwrap();
    settle(&mut value, true);
    // Junk the schema rejects must not be written back, and whatever held it must end up empty.
    if let Some(Value::Object(kept)) = value.get_mut("postman") {
        kept.retain(|key, value| match key.as_str() {
            "info" => value
                .as_object()
                .is_some_and(|info| info.values().any(|one| !one.is_null())),
            "protocolProfileBehavior" => value.is_object(),
            _ => !value.is_null(),
        });
        // Auth with several types left as `null` is kept as is here, and no longer needed once written.
        if let Some(Value::Object(request)) = kept.get_mut("request") {
            request.remove("auth");
        }
        if kept.is_empty() {
            value.as_object_mut().unwrap().remove("postman");
        }
    }
    if let Some(Value::Array(variables)) = value.get_mut("variables") {
        variables.retain(|variable| {
            !variable["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("vault-"))
        });
        if variables.is_empty() {
            value.as_object_mut().unwrap().remove("variables");
        }
    }
    value
}

fn settle(value: &mut Value, sent: bool) {
    match value {
        Value::String(text) => {
            *text = text.replace(":///", "://");
            if sent {
                *text = text.replace("{{vault:", "{{vault-");
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| settle(item, sent)),
        Value::Object(map) => map.iter_mut().for_each(|(key, value)| {
            let skipped = ["scripts", "description", "examples"].contains(&key.as_str());
            settle(value, sent && !skipped);
        }),
        _ => {}
    }
}

/// The first difference. IDs are ignored since every import assigns new ones.
fn difference(before: &Tree, after: &Tree) -> Option<String> {
    if expected(&before.doc) != expected(&after.doc) {
        let text = |doc: &Doc| expected(doc).to_string();
        let (before, after) = (text(&before.doc), text(&after.doc));
        let same = before
            .chars()
            .zip(after.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let around = |text: &str| {
            text.chars()
                .skip(same.saturating_sub(60))
                .take(160)
                .collect::<String>()
        };
        return Some(format!("{}  ≠  {}", around(&before), around(&after)));
    }
    if before.children.len() != after.children.len() {
        return Some(format!("number of children in {}", before.doc.name()));
    }
    before
        .children
        .iter()
        .zip(&after.children)
        .find_map(|(before, after)| difference(before, after))
}
