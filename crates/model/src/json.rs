//! Small helpers to read and write JSON without losing unknown keys.

use s1post_core::{Variable, value_to_text};
use serde_json::{Map, Value};

use crate::{Extra, ModelError};

/// Parses JSON text the way JavaScript does, because the files are written by JavaScript tools.
///
/// Numbers are written one way: `10.0` becomes `10`, so that they read the same when joined into a URL.
/// Half of an emoji surrogate pair becomes U+FFFD, which is what JavaScript sends.
pub(crate) fn parse(text: &str) -> Result<Value, ModelError> {
    let parsed = serde_json::from_str(text).or_else(|error| match replace_lone_surrogates(text) {
        Some(text) => serde_json::from_str(&text),
        None => Err(error),
    });
    match parsed {
        Ok(mut value) => {
            plain_numbers(&mut value);
            Ok(value)
        }
        // The library has no error kind of its own for this case. The file is still valid JSON.
        Err(error) if error.to_string().starts_with("recursion limit") => Err(ModelError::Shape(
            "the file has folders or objects nested too deeply, more than 127 levels".into(),
        )),
        Err(error) => Err(error.into()),
    }
}

/// `None` when nothing needs replacing. The replacement is as long as the original, so error positions stay right.
fn replace_lone_surrogates(text: &str) -> Option<String> {
    let unit = |at: usize| {
        let hex = text.get(at..at + 6)?.strip_prefix("\\u")?;
        u16::from_str_radix(hex, 16).ok()
    };
    let mut out = String::new();
    let mut copied = 0;
    let mut at = 0;
    while let Some(found) = text[at..].find('\\') {
        at += found;
        match (unit(at), unit(at + 6)) {
            (Some(0xd800..=0xdbff), Some(0xdc00..=0xdfff)) => at += 12,
            (Some(0xd800..=0xdfff), _) => {
                out.push_str(&text[copied..at]);
                out.push_str("\\ufffd");
                at += 6;
                copied = at;
            }
            // Skip the character after `\` too, because it may be another `\`.
            _ => at += 1 + text[at + 1..].chars().next().map_or(0, char::len_utf8),
        }
    }
    (copied > 0).then(|| out + &text[copied..])
}

fn plain_numbers(value: &mut Value) {
    match value {
        Value::Number(number) if number.is_f64() => {
            if let Some(whole) = number.as_f64().and_then(whole) {
                *number = whole.into();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(plain_numbers),
        Value::Object(map) => map.values_mut().for_each(plain_numbers),
        _ => {}
    }
}

/// A float with no fraction becomes an integer, when it fits.
pub(crate) fn whole(number: f64) -> Option<i64> {
    (number.fract() == 0.0 && number.abs() < i64::MAX as f64).then_some(number as i64)
}

/// Strings, numbers and booleans read as text. Objects, arrays and null do not.
pub(crate) fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) => Some(value_to_text(value)),
        _ => None,
    }
}

/// An optional value: null means absent, objects and arrays become JSON.
pub(crate) fn optional_text(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| value_to_text(value))
}

/// Truthiness as in JavaScript, because some files write `"disabled": "true"` or `1`.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub(crate) fn put<T: Into<Value>>(map: &mut Map<String, Value>, key: &str, value: Option<T>) {
    if let Some(value) = value {
        map.insert(key.to_owned(), value.into());
    }
}

pub(crate) fn put_list(map: &mut Map<String, Value>, key: &str, list: Vec<Value>) {
    if !list.is_empty() {
        map.insert(key.to_owned(), Value::Array(list));
    }
}

/// Stores what is left of a child object in `extra`, under the key of that object.
pub(crate) fn keep_rest(extra: &mut Extra, key: &str, rest: Map<String, Value>) {
    if !rest.is_empty() {
        extra.insert(key.to_owned(), Value::Object(rest));
    }
}

/// Mixes unknown keys back in. A key already in `target` always wins.
pub(crate) fn merge(target: &mut Map<String, Value>, extra: &Extra) {
    for (key, value) in extra {
        match (target.get_mut(key), value) {
            (None, _) => {
                target.insert(key.clone(), value.clone());
            }
            (Some(Value::Object(inner)), Value::Object(rest)) => merge(inner, rest),
            (Some(Value::Array(list)), Value::Array(rest)) => merge_by_key(list, rest),
            _ => {}
        }
    }
}

/// Leftovers of a list are placed by `key`, because a script may have added or removed elements.
fn merge_by_key(list: &mut [Value], rest: &[Value]) {
    let mut used = vec![false; list.len()];
    for rest in rest.iter().filter_map(Value::as_object) {
        let at = (0..list.len()).find(|&at| !used[at] && list[at].get("key") == rest.get("key"));
        if let Some((at, inner)) = at.and_then(|at| Some((at, list[at].as_object_mut()?))) {
            used[at] = true;
            merge(inner, rest);
        }
    }
}

/// Reads a list of variables. `None` when the value is not a list of variables.
pub(crate) fn variables(value: &Value) -> Option<Vec<Variable>> {
    match value {
        Value::Null => Some(vec![]),
        Value::Array(items) => {
            let items = items.iter().filter_map(Value::as_object);
            Some(items.map(variable).collect())
        }
        Value::Object(map) => {
            let from_pair = |(key, value): (&String, &Value)| Variable::new(key, value.clone());
            Some(map.iter().map(from_pair).collect())
        }
        _ => None,
    }
}

fn variable(item: &Map<String, Value>) -> Variable {
    // Old files put the variable name in `id`.
    let key = ["key", "id"].iter().find_map(|k| scalar(item.get(*k)?));
    // A missing `value` goes into the request as an empty string, while `null` becomes the text "null".
    let mut variable = Variable::new(key.unwrap_or_default(), "");
    for (key, value) in item {
        match key.as_str() {
            "key" => {}
            "value" => variable.value = value.clone(),
            "type" => variable.kind = scalar(value),
            "disabled" => variable.disabled = truthy(value),
            _ => {
                variable.extra.insert(key.clone(), value.clone());
            }
        }
    }
    variable
}

pub(crate) fn write_variables(map: &mut Map<String, Value>, variables: &[Variable]) {
    let one = |variable: &Variable| {
        let mut map = Map::new();
        put(&mut map, "key", Some(variable.key.as_str()));
        put(&mut map, "value", Some(variable.value.clone()));
        put(&mut map, "type", variable.kind.as_deref());
        put(&mut map, "disabled", variable.disabled.then_some(true));
        merge(&mut map, &variable.extra);
        Value::Object(map)
    };
    put_list(map, "variable", variables.iter().map(one).collect());
}
