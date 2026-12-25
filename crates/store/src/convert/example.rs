use s1post_model::{Param, RequestDef};
use serde_json::{Map, Value, json};

use super::{body, fields, request};
use crate::{ExampleDoc, ExampleRequest, ExampleResponse, Field, RequestDoc, tree::new_id};

/// Các khóa đã có chỗ riêng trong `ExampleDoc`.
const KNOWN: [&str; 8] = [
    "id",
    "name",
    "originalRequest",
    "status",
    "code",
    "header",
    "body",
    "_postman_previewlanguage",
];

pub(super) fn to_model(example: &ExampleDoc) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), example.id.clone().into());
    map.insert("name".into(), example.name.clone().into());
    if let Some(sent) = &example.request {
        let request = RequestDef {
            method: sent.method.clone(),
            url: request::url_to_model(&sent.url, &sent.params, &sent.path_params),
            headers: sent.headers.iter().map(fields::param).collect(),
            body: body::to_model(&sent.body),
            ..RequestDef::default()
        };
        map.insert("originalRequest".into(), request.to_value());
    }
    let response = &example.response;
    if !response.reason.is_empty() {
        map.insert("status".into(), response.reason.clone().into());
    }
    if response.status != 0 {
        map.insert("code".into(), response.status.into());
    }
    if !response.language.is_empty() {
        map.insert(
            "_postman_previewlanguage".into(),
            response.language.clone().into(),
        );
    }
    let headers = response.headers.iter().map(
        |field| json!({ "key": field.name, "value": field.value.as_deref().unwrap_or_default() }),
    );
    map.insert("header".into(), headers.collect());
    map.insert("body".into(), response.body.clone().into());
    for (key, value) in &example.other {
        map.entry(key.clone()).or_insert_with(|| value.clone());
    }
    Value::Object(map)
}

pub(super) fn from_model(value: &Value) -> ExampleDoc {
    let empty = Map::new();
    let map = value.as_object().unwrap_or(&empty);
    let text = |key: &str| {
        map.get(key)
            .filter(|value| value.is_string() || value.is_number())
            .map(s1post_core::value_to_text)
    };
    ExampleDoc {
        id: text("id")
            .or_else(|| text("_postman_id"))
            .unwrap_or_else(new_id),
        name: text("name").unwrap_or_default(),
        request: map
            .get("originalRequest")
            .and_then(|request| RequestDef::from_value(request).ok())
            .map(|request| {
                let doc: RequestDoc = request::from_model(&request);
                ExampleRequest {
                    method: doc.method,
                    url: doc.url,
                    params: doc.params,
                    path_params: doc.path_params,
                    headers: doc.headers,
                    body: doc.body,
                }
            }),
        response: ExampleResponse {
            status: map
                .get("code")
                .and_then(Value::as_u64)
                .and_then(|code| code.try_into().ok())
                .unwrap_or_default(),
            reason: text("status").unwrap_or_default(),
            headers: headers(map.get("header")),
            body: text("body").unwrap_or_default(),
            language: text("_postman_previewlanguage").unwrap_or_default(),
        },
        other: map
            .iter()
            .filter(|(key, _)| !KNOWN.contains(&key.as_str()))
            .filter(|(_, value)| !is_empty(value))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    }
}

/// Header của example là một danh sách như header của request, nhưng file cũ có cả dạng chữ.
fn headers(value: Option<&Value>) -> Vec<Field> {
    let request = json!({ "header": value.cloned().unwrap_or_default() });
    let read: Vec<Param> = RequestDef::from_value(&request)
        .map(|request| request.headers)
        .unwrap_or_default();
    read.iter().map(fields::field).collect()
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(list) => list.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => false,
    }
}
