use s1post_core::APP_NAME;
use serde_json::{Map, Value, json};

use crate::Note;

/// Đổi một file request sang `item` của v2.1. `None` khi là loại request mà s1post chưa gửi được.
pub(super) fn request(
    name: &str,
    file: &Value,
    examples: &[Value],
    notes: &mut Vec<Note>,
) -> Option<Value> {
    let name = file.get("name").and_then(Value::as_str).unwrap_or(name);
    let kind = file
        .get("$kind")
        .and_then(Value::as_str)
        .unwrap_or("http-request");
    let mut sent = match kind {
        "http-request" => sent(file),
        "graphql-request" => json!({
            "method": "POST",
            "url": url(file),
            "header": rows(file.get("headers")),
            "body": { "mode": "graphql", "graphql": {
                "query": file.get("query"),
                "variables": file.get("variables"),
            } },
        }),
        other => {
            let kind = other.strip_suffix("-request").unwrap_or(other);
            let text = format!("chưa có chỗ cho request loại {kind} nên nó bị bỏ qua");
            notes.push(Note {
                place: name.to_owned(),
                text,
            });
            return None;
        }
    };
    sent["auth"] = auth(file, name, notes);
    let mut item = json!({
        "name": name,
        "request": sent,
        "event": events(file, name, notes),
        "protocolProfileBehavior": settings(file),
        "response": examples_in_order(examples),
    });
    for (from, to) in [("id", "id"), ("description", "description")] {
        if let Some(value) = file.get(from) {
            item[to] = value.clone();
        }
    }
    Some(item)
}

fn sent(file: &Value) -> Value {
    json!({
        "method": file.get("method").cloned().unwrap_or("GET".into()),
        "url": url(file),
        "header": rows(file.get("headers")),
        "body": body(file.get("body")),
    })
}

fn url(file: &Value) -> Value {
    let mut url = json!({
        "raw": file.get("url").and_then(Value::as_str).unwrap_or_default(),
        "variable": rows(file.get("pathVariables")),
    });
    let query = rows(file.get("queryParams"));
    if !query.is_empty() {
        url["query"] = query.into();
    }
    url
}

/// Danh sách `{key, value}`, hoặc cách viết gọn `tên: giá trị`.
pub(super) fn rows(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(rows)) => rows.clone(),
        Some(Value::Object(map)) => map
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": value }))
            .collect(),
        _ => vec![],
    }
}

fn body(body: Option<&Value>) -> Value {
    let Some(body) = body else { return Value::Null };
    let content = body.get("content").cloned().unwrap_or_default();
    match body.get("type").and_then(Value::as_str).unwrap_or_default() {
        "formdata" => json!({ "mode": "formdata", "formdata": rows(Some(&content)) }),
        "urlencoded" => json!({ "mode": "urlencoded", "urlencoded": rows(Some(&content)) }),
        "file" => json!({ "mode": "file", "file": content }),
        "graphql" => json!({ "mode": "graphql", "graphql": content }),
        language @ ("text" | "json" | "xml" | "html" | "javascript") => json!({
            "mode": "raw",
            "raw": content,
            "options": { "raw": { "language": language } },
        }),
        _ => Value::Null,
    }
}

/// `inherit` nghĩa là lấy của cấp cha, thứ mà v2.1 ghi bằng cách bỏ trống.
pub(super) fn auth(file: &Value, place: &str, notes: &mut Vec<Note>) -> Value {
    let auth = match file.get("auth") {
        Some(Value::Array(list)) => {
            if list.len() > 1 {
                notes.push(Note {
                    place: place.to_owned(),
                    text: format!(
                        "có nhiều cách xác thực, chọn theo địa chỉ. {APP_NAME} chỉ giữ cách đầu tiên"
                    ),
                });
            }
            list.first()
        }
        other => other,
    };
    let kind = auth
        .and_then(|auth| auth.get("type"))
        .and_then(Value::as_str);
    let (Some(auth), Some(kind)) = (auth, kind) else {
        return Value::Null;
    };
    if kind == "inherit" {
        return Value::Null;
    }
    let credentials = rows(auth.get("credentials"));
    let params: Map<String, Value> = credentials
        .iter()
        .filter_map(|row| {
            Some((
                row.get("key")?.as_str()?.to_owned(),
                row.get("value")?.clone(),
            ))
        })
        .collect();
    json!({ "type": kind, (kind): params })
}

pub(super) fn events(file: &Value, place: &str, notes: &mut Vec<Note>) -> Vec<Value> {
    let scripts = file.get("scripts").and_then(Value::as_array);
    let mut events = vec![];
    for script in scripts.into_iter().flatten() {
        let kind = script
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let listen = match kind {
            "beforeRequest" | "http:beforeRequest" | "beforeQuery" => "prerequest",
            "afterResponse" | "http:afterResponse" => "test",
            _ => {
                let text = format!("script chạy ở lúc “{kind}” chưa có trong {APP_NAME} nên bị bỏ");
                notes.push(Note {
                    place: place.to_owned(),
                    text,
                });
                continue;
            }
        };
        events.push(json!({ "listen": listen, "script": { "exec": script.get("code") } }));
    }
    events
}

fn settings(file: &Value) -> Value {
    let mut settings = file.get("settings").cloned().unwrap_or_else(|| json!({}));
    if let Some(Value::Array(names)) = settings.get("disabledSystemHeaders") {
        let names = names.iter().filter_map(Value::as_str);
        settings["disabledSystemHeaders"] = names.map(|name| (name.to_owned(), true)).collect();
    }
    settings
}

fn examples_in_order(files: &[Value]) -> Vec<Value> {
    let mut files: Vec<&Value> = files.iter().collect();
    files.sort_by(|a, b| super::order(a).total_cmp(&super::order(b)));
    files.into_iter().map(example).collect()
}

fn example(file: &Value) -> Value {
    let none = Value::Null;
    let response = file.get("response").unwrap_or(&none);
    let body = response.get("body").unwrap_or(&none);
    let mut example = json!({
        "name": file.get("name"),
        "code": response.get("statusCode"),
        "status": response.get("statusText"),
        "header": rows(response.get("headers")),
        "body": body.get("content"),
        "_postman_previewlanguage": body.get("type"),
    });
    if let Some(request) = file.get("request") {
        example["originalRequest"] = sent(request);
    }
    example
}
