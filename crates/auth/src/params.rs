use s1post_core::{Auth, value_to_text};
use serde_json::{Map, Value};

use crate::AuthError;

/// Tham số có nội dung. Postman coi `null`, chuỗi rỗng, `0` và `false` đều là chưa điền.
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

/// Tham số là một object JSON, viết dạng chuỗi hoặc object. Chưa điền thì là object rỗng.
pub fn object(auth: &Auth, key: &str, name: &str) -> Result<Map<String, Value>, AuthError> {
    let value = match auth.params.get(key) {
        Some(Value::String(text)) if !text.trim().is_empty() => serde_json::from_str(text)
            // Không kèm lỗi gốc: nó có thể trích lại nội dung người dùng gõ.
            .map_err(|error| {
                AuthError::Invalid(format!(
                    "{name} không phải JSON hợp lệ (dòng {}, cột {})",
                    error.line(),
                    error.column()
                ))
            })?,
        None | Some(Value::Null | Value::String(_)) => Value::Object(Map::new()),
        Some(value) => value.clone(),
    };
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(AuthError::Invalid(format!(
            "{name} phải là một object JSON"
        ))),
    }
}
