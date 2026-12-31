//! Where a collection came from in an API specification. Kept in the unknown keys of the item, so a
//! version of the app that does not know it keeps it too.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The key in the file of a collection or request.
pub const SPEC_KEY: &str = "spec";

/// A part of a mark nobody can vouch for, so it is asked about.
pub const UNKNOWN_MARK: &str = "?";

/// What a collection remembers about its specification.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CollectionSpec {
    /// A path, relative to the workspace folder when inside it, or an http(s) address. Empty when
    /// the collection is not linked.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The import options that are not the default.
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub options: Map<String, Value>,
    /// The document as it was when something was last taken from it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hash: String,
    /// When that was, in milliseconds since 1970.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied: Option<i64>,
    /// The server addresses the document gave then. Requests go there, so a change is only reported.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub servers: String,
    /// Operations the user does not want as requests.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
}

/// What a request remembers about the operation it was made from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RequestSpec {
    /// `GET /pets/{petId}`, as written in the specification.
    pub at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub operation: String,
    /// Fingerprints of what the specification gave, as one line of JSON so the file stays short.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub seen: String,
}

fn read<T: for<'de> Deserialize<'de>>(extra: &Map<String, Value>) -> Option<T> {
    serde_json::from_value(extra.get(SPEC_KEY)?.clone()).ok()
}

fn write<T: Serialize>(extra: &mut Map<String, Value>, spec: &T) {
    match serde_json::to_value(spec) {
        Ok(value) if value.as_object().is_some_and(|map| !map.is_empty()) => {
            extra.insert(SPEC_KEY.to_owned(), value);
        }
        _ => {
            extra.shift_remove(SPEC_KEY);
        }
    }
}

impl CollectionSpec {
    pub fn of(extra: &Map<String, Value>) -> Option<Self> {
        read(extra)
    }

    pub fn put(&self, extra: &mut Map<String, Value>) {
        write(extra, self);
    }
}

impl RequestSpec {
    pub fn of(extra: &Map<String, Value>) -> Option<Self> {
        read(extra)
    }

    pub fn put(&self, extra: &mut Map<String, Value>) {
        write(extra, self);
    }
}

/// Two machines may each take from the specification. What both marks agree on stays; the rest
/// becomes unknown, so the next comparison asks instead of guessing.
pub(crate) fn join_marks(mine: &Value, theirs: &Value) -> Value {
    let (Value::Object(mine), Value::Object(theirs)) = (mine, theirs) else {
        return mine.clone();
    };
    let mut joined = mine.clone();
    for (key, value) in theirs {
        joined.entry(key.clone()).or_insert_with(|| value.clone());
    }
    for (key, value) in &mut joined {
        let other = theirs.get(key);
        *value = match (mine.get(key), other) {
            (Some(one), Some(other)) if key == "seen" => Value::String(join_seen(one, other)),
            (Some(one), Some(other)) if one != other => match key.as_str() {
                "leftOut" => union(one, other),
                _ => one.clone(),
            },
            _ => continue,
        };
    }
    Value::Object(joined)
}

fn union(one: &Value, other: &Value) -> Value {
    let mut all = one.as_array().cloned().unwrap_or_default();
    for item in other.as_array().into_iter().flatten() {
        if !all.contains(item) {
            all.push(item.clone());
        }
    }
    Value::Array(all)
}

fn join_seen(mine: &Value, theirs: &Value) -> String {
    let read = |value: &Value| serde_json::from_str::<Value>(value.as_str().unwrap_or_default());
    match (read(mine), read(theirs)) {
        (Ok(mine), Ok(theirs)) => common(&mine, &theirs).to_string(),
        _ => String::new(),
    }
}

fn common(mine: &Value, theirs: &Value) -> Value {
    if mine == theirs {
        return mine.clone();
    }
    let (Value::Object(mine), Value::Object(theirs)) = (mine, theirs) else {
        return Value::String(UNKNOWN_MARK.into());
    };
    let unknown = Value::String(UNKNOWN_MARK.into());
    let mut kept: Map<String, Value> = mine
        .iter()
        .map(|(key, value)| {
            let value = theirs
                .get(key)
                .map_or_else(|| unknown.clone(), |other| common(value, other));
            (key.clone(), value)
        })
        .collect();
    for key in theirs.keys() {
        kept.entry(key.clone()).or_insert_with(|| unknown.clone());
    }
    Value::Object(kept)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn marks_from_two_machines_keep_what_both_saw() {
        let mine = json!({ "at": "GET /a", "seen": json!({"name": "1", "params": {"p": "+2", "q": "+3"}}).to_string() });
        let theirs = json!({ "at": "GET /a", "seen": json!({"name": "1", "params": {"p": "+9"}}).to_string() });
        let joined = join_marks(&mine, &theirs);
        let seen: Value = serde_json::from_str(joined["seen"].as_str().unwrap()).unwrap();
        assert_eq!(seen, json!({"name": "1", "params": {"p": "?", "q": "?"}}));
        assert_eq!(joined["at"], "GET /a");
    }

    #[test]
    fn an_empty_record_leaves_no_key_behind() {
        let mut extra = Map::new();
        CollectionSpec {
            source: "shop.yaml".into(),
            ..Default::default()
        }
        .put(&mut extra);
        assert!(extra.contains_key(SPEC_KEY));
        CollectionSpec::default().put(&mut extra);
        assert!(extra.is_empty());
    }
}
