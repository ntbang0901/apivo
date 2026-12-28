//! Read and re-export hundreds of real collections, to see what gets lost on the way.

use s1post_model::{Collection, UrlDef};
use s1post_store::collection_to_model;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

use super::{PostmanCollection, tests::outline};
use crate::{Format, Source, testing::read};

/// Run with `S1POST_REAL_COLLECTIONS=<dir>`, each collection at `<dir>/*/collection.json`.
#[test]
fn real_collections_survive_the_round_trip() {
    let Ok(folder) = std::env::var("S1POST_REAL_COLLECTIONS") else {
        return;
    };
    let mut count = 0;
    let mut lost = BTreeMap::<String, (usize, String)>::new();
    let mut lose = |place: &str, sample: String| {
        let kind: Vec<&str> = place
            .split('/')
            .filter(|part| part.parse::<u32>().is_err())
            .collect();
        lost.entry(kind.join("/")).or_insert((0, sample)).0 += 1;
    };
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path().join("collection.json");
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(before) = Collection::parse(&bytes) else {
            let source = Source {
                name: "collection.json",
                bytes: &bytes,
            };
            let old = PostmanCollection
                .recognizes(&source)
                .then(|| read("collection.json", &bytes));
            let wanted = String::from_utf8_lossy(&bytes)
                .matches("\"rawModeData\"")
                .count();
            println!(
                "{}: {wanted} rawModeData, {:?}",
                path.display(),
                old.map(|old| old.map(|old| outline(&old.collections[0]).len()))
            );
            continue;
        };
        count += 1;
        let bundle = match read("collection.json", &bytes) {
            Ok(bundle) => bundle,
            Err(error) => {
                lose("whole file", format!("{}: {error}", path.display()));
                continue;
            }
        };
        let after = collection_to_model(&bundle.collections[0]);
        for (place, what) in differences(&essence(&before.to_value()), &essence(&after.to_value()))
        {
            lose(&place, format!("{}: {place}: {what}", path.display()));
        }
    }
    println!("read {count} collections");
    assert!(count > 0);
    assert!(lost.is_empty(), "{lost:#?}");
}

/// Drop what is only a matter of notation: empty keys, default types, how URLs are split, how scripts are split into
/// lines, the descriptions the source app adds to headers, and disabled scripts (already noted).
fn essence(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut kept = Map::new();
            for (key, value) in map {
                let value = match (key.as_str(), value) {
                    ("body", Value::Object(body))
                        if body.get("mode").is_some_and(|mode| mode == "raw")
                            && body.contains_key("raw") =>
                    {
                        let language = body
                            .get("options")
                            .and_then(|all| all["raw"]["language"].as_str());
                        match language {
                            _ if map.contains_key("code") => text(&body["raw"]).into(),
                            None | Some("text") => text(&body["raw"]).into(),
                            Some(language) => json!([body["raw"], language]),
                        }
                    }
                    ("request", Value::Object(request)) => {
                        let mut request = request.clone();
                        let outside = map.get("description").cloned().unwrap_or_default();
                        request.entry("description").or_insert(outside);
                        essence(&request.into())
                    }
                    ("description", _) if map.contains_key("request") => Value::Null,
                    ("variables", Value::String(text)) => {
                        serde_json::from_str(text).unwrap_or(value.clone())
                    }
                    ("id" | "secret", _) => Value::Null,
                    ("event", _) => scripts(value),
                    ("url", _) => address(value),
                    ("description", Value::Object(text)) => text["content"].clone(),
                    ("header", Value::Array(rows)) => rows
                        .iter()
                        .map(|row| {
                            json!([row["key"], text(&row["value"]), row["disabled"] == true])
                        })
                        .collect(),
                    (
                        "equals" | "warning" | "headerFamily" | "uuid" | "options"
                        | "originalRequest",
                        _,
                    ) => Value::Null,
                    ("enabled", Value::Bool(true)) | ("disabled", Value::Bool(false)) => {
                        Value::Null
                    }
                    ("type", _)
                        if ["text", "string", "any", "default", "number"]
                            .iter()
                            .any(|kind| value == kind) =>
                    {
                        Value::Null
                    }
                    _ => essence(value),
                };
                let is_empty = matches!(&value, Value::Null)
                    || value.as_array().is_some_and(Vec::is_empty)
                    || value.as_object().is_some_and(Map::is_empty)
                    || value == "";
                if !is_empty {
                    kept.insert(key.clone(), value);
                }
            }
            kept.into()
        }
        Value::Array(items) => items.iter().map(essence).collect(),
        other => other.clone(),
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn address(value: &Value) -> Value {
    let mut url = UrlDef::from_value(value);
    // Some tools split the URL wrongly while the raw string is right.
    if let Some(raw) = value["raw"].as_str() {
        let whole = UrlDef::parse(raw);
        (url.protocol, url.host, url.port, url.path) =
            (whole.protocol, whole.host, whole.port, whole.path);
    }
    let rows: Vec<Value> = url
        .query
        .iter()
        .map(|row| json!([row.key, row.value, row.disabled]))
        .collect();
    let variables: Vec<Value> = url
        .variables
        .iter()
        .map(|one| json!([one.key, one.value]))
        .collect();
    json!([url.text(), rows, variables])
}

fn scripts(events: &Value) -> Value {
    let mut sources = Map::new();
    for event in events.as_array().into_iter().flatten() {
        let lines = event["script"]["exec"].as_array().into_iter().flatten();
        let source: Vec<&str> = lines.filter_map(Value::as_str).collect();
        let source = source.join("\n");
        if event["disabled"] != true && !source.trim().is_empty() {
            let all = sources
                .entry(event["listen"].as_str().unwrap_or_default())
                .or_insert("".into());
            *all = format!("{}{source}\n", all.as_str().unwrap_or_default()).into();
        }
    }
    sources.into()
}

fn differences(before: &Value, after: &Value) -> Vec<(String, String)> {
    let mut found = vec![];
    compare("", before, after, &mut found);
    found
}

fn compare(place: &str, before: &Value, after: &Value, found: &mut Vec<(String, String)>) {
    match (before, after) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                let inside = format!("{place}/{key}");
                compare(&inside, value, b.get(key).unwrap_or(&Value::Null), found);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(&format!("{place}/{index}"), a, b, found);
            }
        }
        _ if before == after => {}
        _ => {
            let short = |value: &Value| value.to_string().chars().take(80).collect::<String>();
            found.push((
                place.to_owned(),
                format!("{} -> {}", short(before), short(after)),
            ));
        }
    }
}
