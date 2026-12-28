use s1post_core::{Auth, value_to_text};
use serde_json::{Map, Value};

use crate::AuthError;

/// A parameter with content. `null`, an empty string, `0` and `false` all count as not filled in.
pub fn filled(auth: &Auth, key: &str) -> Option<String> {
    match auth.params.get(key)? {
        Value::Null | Value::Bool(false) => None,
        Value::Number(number) if number.as_f64() == Some(0.0) => None,
        value => Some(value_to_text(value)).filter(|text| !text.is_empty()),
    }
}

pub fn required(auth: &Auth, key: &str, name: &'static str) -> Result<String, AuthError> {
    filled(auth, key).ok_or(AuthError::Missing(name))
}

/// A parameter that is a JSON object, written as a string or an object. Not filled in means an empty object.
pub fn object(auth: &Auth, key: &str, name: &str) -> Result<Map<String, Value>, AuthError> {
    let value = match auth.params.get(key) {
        Some(Value::String(text)) if !text.trim().is_empty() => serde_json::from_str(text)
            // The original error is left out: it may quote what the user typed.
            .map_err(|error| {
                AuthError::Invalid(format!(
                    "{name} is not valid JSON (line {}, column {})",
                    error.line(),
                    error.column()
                ))
            })?,
        None | Some(Value::Null | Value::String(_)) => Value::Object(Map::new()),
        Some(value) => value.clone(),
    };
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(AuthError::Invalid(format!("{name} must be a JSON object"))),
    }
}
