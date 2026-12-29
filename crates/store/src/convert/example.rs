use apivo_model::{Param, RequestDef};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{body, fields, request};
use crate::{
    CompareRules, ExampleDoc, ExampleRequest, ExampleResponse, Field, RequestDoc, tree::new_id,
};

/// Keys that already have their own field in `ExampleDoc`.
const KNOWN: [&str; 10] = [
    "id",
    "name",
    "originalRequest",
    "status",
    "code",
    "header",
    "body",
    "_postman_previewlanguage",
    OWN,
    EARLIER_OWN,
];

/// The collection format has no place for these but keeps unknown keys, so importing again loses
/// nothing.
const OWN: &str = "x-apivo";
/// What files exported under the earlier name of the app hold instead.
const EARLIER_OWN: &str = "x-s1post";

#[derive(Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Own {
    /// A binary body as base64.
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cut: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    baseline: bool,
    #[serde(skip_serializing_if = "is_default")]
    rules: CompareRules,
}

fn is_default(rules: &CompareRules) -> bool {
    *rules == CompareRules::default()
}

/// Stands in for a binary body in an exported file.
const BINARY: &str = "This body is binary data, which this format cannot hold in an example.";
/// What files written before messages were English hold instead.
const BINARY_BEFORE: &str = "Body này là dữ liệu nhị phân, Postman không giữ được trong ví dụ.";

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
    let listed = RequestDef {
        headers: response.headers.iter().map(fields::param).collect(),
        ..RequestDef::default()
    };
    let mut headers = listed.to_value()["header"].take();
    for header in headers.as_array_mut().into_iter().flatten() {
        if header["value"].is_null() {
            header["value"] = "".into();
        }
    }
    map.insert("header".into(), headers);
    let mut own = Own {
        cut: response.cut,
        baseline: example.baseline,
        rules: example.rules.clone(),
        ..Own::default()
    };
    if response.base64 {
        map.insert("body".into(), BINARY.into());
        own.body = Some(response.body.clone());
    } else {
        map.insert("body".into(), response.body.clone().into());
    }
    if own != Own::default() {
        map.insert(OWN.into(), json!(own));
    }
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
            .map(apivo_core::value_to_text)
    };
    let own: Own = map
        .get(OWN)
        .or_else(|| map.get(EARLIER_OWN))
        .and_then(|own| Own::deserialize(own).ok())
        .unwrap_or_default();
    let body = text("body").unwrap_or_default();
    // If the user wrote another body outside the app, the old binary one no longer applies.
    let bytes = own.body.filter(|_| body == BINARY || body == BINARY_BEFORE);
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
            base64: bytes.is_some(),
            cut: own.cut,
            body: bytes.unwrap_or(body),
            language: text("_postman_previewlanguage").unwrap_or_default(),
        },
        baseline: own.baseline,
        rules: own.rules,
        other: map
            .iter()
            .filter(|(key, _)| !KNOWN.contains(&key.as_str()))
            .filter(|(_, value)| !is_empty(value))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    }
}

/// The headers of an example are a list like a request's, but old files also use the text form.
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
