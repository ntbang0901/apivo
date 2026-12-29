//! JSON Patch with the four operations an edit needs.

use serde::Deserialize;
use serde_json::Value;

use crate::COVERED;

#[derive(Clone, Debug, Deserialize)]
pub struct Operation {
    pub op: String,
    pub path: String,
    #[serde(default)]
    pub value: Option<Value>,
}

/// Applies every operation, or none. Errors are sentences for the agent.
pub fn apply(document: &Value, operations: &[Operation]) -> Result<Value, String> {
    let mut changed = document.clone();
    for operation in operations {
        one(&mut changed, operation)?;
    }
    Ok(changed)
}

/// Whether writing this would put the cover over a real value.
pub fn writes_cover(operations: &[Operation]) -> bool {
    operations.iter().any(|one| {
        let value = one.value.as_ref();
        one.path.contains(COVERED) || value.is_some_and(|value| holds_cover(value))
    })
}

pub fn holds_cover(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains(COVERED),
        Value::Array(items) => items.iter().any(holds_cover),
        Value::Object(fields) => fields
            .iter()
            .any(|(name, value)| name.contains(COVERED) || holds_cover(value)),
        _ => false,
    }
}

fn one(document: &mut Value, operation: &Operation) -> Result<(), String> {
    let Operation { op, path, value } = operation;
    let needed = || {
        value
            .clone()
            .ok_or_else(|| format!("the operation \"{op}\" on {path} needs a value"))
    };
    let missing = || format!("there is nothing at {path}");
    if path.is_empty() {
        return match &**op {
            "test" if *document == needed()? => Ok(()),
            "test" => Err("the test of the whole document failed".into()),
            "add" | "replace" => {
                *document = needed()?;
                Ok(())
            }
            _ => Err("the whole document cannot be removed".into()),
        };
    }
    let (parent, last) = path
        .rsplit_once('/')
        .ok_or_else(|| format!("{path} is not a JSON Pointer: it must start with /"))?;
    let last = last.replace("~1", "/").replace("~0", "~");
    let parent = document.pointer_mut(parent).ok_or_else(missing)?;
    match parent {
        Value::Object(fields) => match &**op {
            "add" => {
                fields.insert(last, needed()?);
            }
            "replace" => *fields.get_mut(&last).ok_or_else(missing)? = needed()?,
            "remove" => {
                fields.shift_remove(&last).ok_or_else(missing)?;
            }
            "test" if fields.get(&last) == Some(&needed()?) => {}
            "test" => return Err(format!("the test at {path} failed")),
            _ => return Err(format!("unknown operation \"{op}\"")),
        },
        Value::Array(items) => {
            let at = match &*last {
                "-" if op == "add" => items.len(),
                index => index.parse().map_err(|_| missing())?,
            };
            match &**op {
                "add" if at <= items.len() => items.insert(at, needed()?),
                "replace" => *items.get_mut(at).ok_or_else(missing)? = needed()?,
                "remove" if at < items.len() => {
                    items.remove(at);
                }
                "test" if items.get(at) == Some(&needed()?) => {}
                "test" => return Err(format!("the test at {path} failed")),
                "add" | "remove" => return Err(missing()),
                _ => return Err(format!("unknown operation \"{op}\"")),
            }
        }
        _ => return Err(missing()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn ops(list: Value) -> Vec<Operation> {
        serde_json::from_value(list).unwrap()
    }

    #[test]
    fn adds_removes_replaces_and_tests() {
        let document = json!({ "url": "/a", "headers": [{ "name": "A" }], "a/b": { "~": 1 } });
        let patch = ops(json!([
            { "op": "test", "path": "/url", "value": "/a" },
            { "op": "replace", "path": "/url", "value": "/b" },
            { "op": "add", "path": "/headers/-", "value": { "name": "C" } },
            { "op": "add", "path": "/headers/1", "value": { "name": "B" } },
            { "op": "remove", "path": "/headers/0" },
            { "op": "replace", "path": "/a~1b/~0", "value": 2 },
            { "op": "add", "path": "/name", "value": "Đơn 🚚" },
        ]));
        assert_eq!(
            apply(&document, &patch).unwrap(),
            json!({ "url": "/b", "headers": [{ "name": "B" }, { "name": "C" }],
                "a/b": { "~": 2 }, "name": "Đơn 🚚" })
        );
    }

    #[test]
    fn one_bad_operation_changes_nothing() {
        let document = json!({ "url": "/a", "headers": [] });
        for bad in [
            json!({ "op": "replace", "path": "/missing", "value": 1 }),
            json!({ "op": "remove", "path": "/headers/0" }),
            json!({ "op": "add", "path": "/headers/5", "value": 1 }),
            json!({ "op": "test", "path": "/url", "value": "/other" }),
            json!({ "op": "move", "path": "/url" }),
            json!({ "op": "add", "path": "url", "value": 1 }),
            json!({ "op": "replace", "path": "/url" }),
            json!({ "op": "remove", "path": "" }),
        ] {
            let patch = ops(json!([{ "op": "replace", "path": "/url", "value": "/b" }, bad]));
            assert!(apply(&document, &patch).is_err(), "{patch:?}");
        }
    }

    #[test]
    fn the_cover_is_noticed_wherever_it_is_written() {
        let patch = ops(json!([{ "op": "add", "path": "/h", "value": [{ "v": "Bearer •••" }] }]));
        assert!(writes_cover(&patch));
        let patch = ops(json!([{ "op": "add", "path": "/h", "value": "Bearer {{token}}" }]));
        assert!(!writes_cover(&patch));
    }
}
