//! Takes one field out of a store's document and writes it as text.

use serde_json::Value;

use crate::Trouble;

/// `document` is an object of fields (HashiCorp) or a string (other stores).
pub(crate) fn extract(document: &Value, field: Option<&str>) -> Result<String, Trouble> {
    let parsed;
    let found = match field {
        None => match document {
            Value::Object(fields) if fields.len() == 1 => fields.values().next(),
            Value::Object(fields) if fields.is_empty() => {
                return Err(Trouble::missing("this secret has no fields"));
            }
            Value::Object(fields) => {
                return Err(Trouble::missing(format!(
                    "this secret has several fields: {}. Add #<field-name> to the location",
                    names(fields.keys())
                )));
            }
            other => Some(other),
        },
        Some(field) => {
            let document = match document {
                Value::String(text) => {
                    parsed = serde_json::from_str::<Value>(text).map_err(|_| {
                        Trouble::missing(format!(
                            "this value is not JSON, so it has no field \"{field}\". Remove \
                                #{field} to take the whole value"
                        ))
                    })?;
                    &parsed
                }
                other => other,
            };
            if field.starts_with('/') {
                document.pointer(field)
            } else {
                document.get(field)
            }
        }
    };
    let Some(found) = found else {
        let field = field.unwrap_or_default();
        let known = document
            .as_object()
            .map(|fields| format!(". It has: {}", names(fields.keys())))
            .unwrap_or_default();
        return Err(Trouble::missing(format!(
            "this secret has no field \"{field}\"{known}"
        )));
    };
    match found {
        Value::String(text) if !text.is_empty() => Ok(text.clone()),
        Value::String(_) | Value::Null => Err(Trouble::missing(
            "the value at this location is empty in the store",
        )),
        other => Ok(other.to_string()),
    }
}

fn names<'a>(keys: impl Iterator<Item = &'a String>) -> String {
    let all: Vec<&str> = keys.take(20).map(String::as_str).collect();
    all.join(", ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn numbers_and_objects_become_text_and_empty_values_are_errors() {
        let document = json!({
            "khóa": "giá trị 🔑", "số": 9007199254740993_u64, "bật": true,
            "sâu": { "a": [1, { "b": "c" }] }, "trống": "", "không": null,
        });
        let get = |field| extract(&document, Some(field));
        assert_eq!(get("khóa").unwrap(), "giá trị 🔑");
        assert_eq!(get("số").unwrap(), "9007199254740993");
        assert_eq!(get("bật").unwrap(), "true");
        assert_eq!(get("/sâu/a/1/b").unwrap(), "c");
        assert_eq!(get("sâu").unwrap(), r#"{"a":[1,{"b":"c"}]}"#);
        assert!(get("trống").is_err() && get("không").is_err());
        let error = get("thiếu").unwrap_err().message;
        assert!(
            error.contains("\"thiếu\"") && error.contains("khóa"),
            "{error}"
        );
        assert!(
            extract(&document, None)
                .unwrap_err()
                .message
                .contains("several fields")
        );
    }

    #[test]
    fn a_single_field_needs_no_name_and_a_json_text_can_be_looked_into() {
        assert_eq!(extract(&json!({ "a": "x" }), None).unwrap(), "x");
        let text = json!(r#"{"password":"p"}"#);
        assert_eq!(extract(&text, Some("password")).unwrap(), "p");
        assert_eq!(extract(&text, None).unwrap(), r#"{"password":"p"}"#);
        assert!(extract(&json!("plain text"), Some("a")).is_err());
        let empty = extract(&json!({}), None).unwrap_err().message;
        assert_eq!(empty, "this secret has no fields");
    }
}
