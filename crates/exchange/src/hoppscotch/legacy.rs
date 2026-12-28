//! Requests of the first Hoppscotch versions: the address split into `url` and `path`, auth and body directly
//! in the request. Files exported back then are still in many people's repos.

use serde_json::{Map, Value, json};

use crate::foreign::{field_of, list_of};

/// Rewrite into the new shape, or `None` when this is not a first-generation request.
pub(super) fn upgrade(raw: &Value) -> Option<Value> {
    if raw.get("endpoint").is_some() {
        return None;
    }
    let base = raw.get("url")?.as_str()?;
    let path = raw.get("path")?.as_str()?;
    let mut request = raw.as_object()?.clone();
    request.insert("endpoint".into(), format!("{base}{path}").into());
    if field_of(raw, "name").is_empty() {
        request.insert("name".into(), field_of(raw, "label").into());
    }
    request.insert("auth".into(), auth(raw));
    request.insert("body".into(), body(raw));
    Some(Value::Object(request))
}

fn auth(raw: &Value) -> Value {
    match field_of(raw, "auth").as_str() {
        "Basic Auth" => json!({ "authType": "basic", "username": field_of(raw, "httpUser"),
            "password": field_of(raw, "httpPassword") }),
        "Bearer Token" => json!({ "authType": "bearer", "token": field_of(raw, "bearerToken") }),
        "OAuth 2.0" => json!({ "authType": "oauth-2", "token": field_of(raw, "bearerToken") }),
        _ => json!({ "authType": "none" }),
    }
}

/// The old version only sends a body with these methods, even if the box still has text.
fn body(raw: &Value) -> Value {
    let method = field_of(raw, "method");
    let mime = field_of(raw, "contentType");
    let sends = matches!(method.as_str(), "POST" | "PUT" | "PATCH" | "DELETE");
    let typed = field_of(raw, "rawParams");
    let rows: Vec<&Value> = list_of(raw, "bodyParams")
        .iter()
        .filter(|row| !field_of(row, "key").is_empty())
        .collect();
    let written = raw["rawInput"] == Value::Bool(true);
    if !sends || (written && typed.is_empty()) || (!written && rows.is_empty()) {
        return json!({ "contentType": null, "body": null });
    }
    let content: Value = match mime.as_str() {
        _ if written => typed.into(),
        "multipart/form-data" => rows.iter().map(|row| (*row).clone()).collect(),
        "application/x-www-form-urlencoded" => rows
            .iter()
            .map(|row| {
                let off = if row["active"] == Value::Bool(false) {
                    "#"
                } else {
                    ""
                };
                format!("{off}{}: {}", field_of(row, "key"), field_of(row, "value"))
            })
            .collect::<Vec<_>>()
            .join("\n")
            .into(),
        _ => {
            let pairs: Map<String, Value> = rows
                .iter()
                .filter(|row| row["active"] != Value::Bool(false))
                .map(|row| (field_of(row, "key"), field_of(row, "value").into()))
                .collect();
            Value::Object(pairs).to_string().into()
        }
    };
    json!({ "contentType": mime, "body": content })
}
