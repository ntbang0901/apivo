//! The JSON file Bruno exports, converted to the shape of OpenCollection.

use serde_json::{Value, json};

use super::assert;
use crate::foreign::{field_of, list_of};

pub(super) fn collection(export: &Value) -> Value {
    let root = &export["root"]["request"];
    json!({
        "info": { "name": field_of(export, "name") },
        "request": defaults(root),
        "docs": field_of(&export["root"], "docs"),
        "items": items(list_of(export, "items")),
        "environments": list_of(export, "environments")
            .iter()
            .map(|environment| json!({
                "name": field_of(environment, "name"),
                "color": field_of(environment, "color"),
                "variables": rows(list_of(environment, "variables")),
            }))
            .collect::<Vec<_>>(),
    })
}

fn rows(list: &[Value]) -> Vec<Value> {
    list.iter()
        .map(|row| {
            let mut row = row.clone();
            if row.is_object() {
                let off = row["enabled"] == Value::Bool(false);
                row["disabled"] = off.into();
            }
            row
        })
        .collect()
}

fn defaults(request: &Value) -> Value {
    let runtime = runtime(request);
    json!({
        "headers": rows(list_of(request, "headers")),
        "auth": auth(&request["auth"]),
        "variables": runtime["variables"].clone(),
        "scripts": runtime["scripts"].clone(),
        "actions": runtime["actions"].clone(),
    })
}

fn items(list: &[Value]) -> Vec<Value> {
    list.iter()
        .map(|item| {
            let kind = field_of(item, "type");
            let mut info = json!({ "name": field_of(item, "name") });
            info["seq"] = item["seq"].clone();
            if kind == "folder" {
                let root = &item["root"];
                if info["seq"].is_null() {
                    info["seq"] = root["meta"]["seq"].clone();
                }
                return json!({
                    "info": info,
                    "request": defaults(&root["request"]),
                    "docs": field_of(root, "docs"),
                    "items": items(list_of(item, "items")),
                });
            }
            let request = &item["request"];
            let is_graphql = kind == "graphql-request";
            if kind == "ws-request" {
                info["type"] = "websocket".into();
                return socket(info, request);
            }
            info["type"] = match kind.as_str() {
                "http-request" => "http",
                "graphql-request" => "graphql",
                "grpc-request" => "grpc",
                "js" => "script",
                other => other,
            }
            .into();
            let body = &request["body"];
            let http = json!({
                "method": field_of(request, "method"),
                "url": field_of(request, "url").split('?').next(),
                "headers": rows(list_of(request, "headers")),
                "params": rows(list_of(request, "params")),
                "body": match is_graphql {
                    true => body["graphql"].clone(),
                    false => content(body),
                },
                "auth": auth(&request["auth"]),
            });
            // Without a params table keep the address, so what follows `?` is not lost.
            let mut http = http;
            if list_of(request, "params").is_empty() {
                http["url"] = field_of(request, "url").into();
            }
            let mut document = json!({
                "info": info,
                "runtime": runtime(request),
                "settings": item["settings"].clone(),
                "docs": field_of(request, "docs"),
            });
            document[if is_graphql { "graphql" } else { "http" }] = http;
            document
        })
        .collect()
}

fn socket(info: Value, request: &Value) -> Value {
    let messages: Vec<Value> = list_of(&request["body"], "ws")
        .iter()
        .map(|one| {
            json!({
                "title": field_of(one, "name"),
                "message": { "type": field_of(one, "type"), "data": field_of(one, "content") },
            })
        })
        .collect();
    json!({
        "info": info,
        "websocket": {
            "url": field_of(request, "url"),
            "headers": rows(list_of(request, "headers")),
            "auth": auth(&request["auth"]),
            "message": messages,
        },
        "runtime": runtime(request),
        "docs": field_of(request, "docs"),
    })
}

fn content(body: &Value) -> Value {
    let raw = |kind: &str, key: &str| json!({ "type": kind, "data": field_of(body, key) });
    match field_of(body, "mode").as_str() {
        "json" => raw("json", "json"),
        "text" => raw("text", "text"),
        "xml" => raw("xml", "xml"),
        "sparql" => raw("sparql", "sparql"),
        "formUrlEncoded" => {
            json!({ "type": "form-urlencoded", "data": rows(list_of(body, "formUrlEncoded")) })
        }
        "multipartForm" => {
            json!({ "type": "multipart-form", "data": rows(list_of(body, "multipartForm")) })
        }
        "file" => {
            json!({ "type": "file", "data": list_of(body, "file") })
        }
        _ => Value::Null,
    }
}

fn auth(auth: &Value) -> Value {
    let mode = field_of(auth, "mode");
    match mode.as_str() {
        "" | "inherit" => "inherit".into(),
        "oauth2" => {
            let get = |key: &str| field_of(&auth["oauth2"], key);
            let flow = match get("grantType").as_str() {
                "password" => "resource_owner_password_credentials".to_owned(),
                flow => flow.to_owned(),
            };
            let placement = match get("tokenPlacement").as_str() {
                "url" | "query" => json!({ "query": get("tokenQueryKey") }),
                _ => json!({ "header": get("tokenHeaderPrefix") }),
            };
            json!({
                "type": "oauth2",
                "flow": flow,
                "accessTokenUrl": get("accessTokenUrl"),
                "refreshTokenUrl": get("refreshTokenUrl"),
                "authorizationUrl": get("authorizationUrl"),
                "callbackUrl": get("callbackUrl"),
                "scope": get("scope"),
                "state": get("state"),
                "credentials": {
                    "clientId": get("clientId"),
                    "clientSecret": get("clientSecret"),
                    "placement": get("credentialsPlacement"),
                },
                "resourceOwner": { "username": get("username"), "password": get("password") },
                "pkce": { "disabled": auth["oauth2"]["pkce"] != Value::Bool(true) },
                "tokenConfig": { "placement": placement },
                "additionalParameters": auth["oauth2"]["additionalParameters"].clone(),
            })
        }
        mode => {
            let mut found = auth[mode].clone();
            if !found.is_object() {
                found = json!({});
            }
            found["type"] = mode.into();
            found
        }
    }
}

fn runtime(request: &Value) -> Value {
    let mut scripts = vec![];
    for (code, kind) in [
        (&request["script"]["req"], "before-request"),
        (&request["script"]["res"], "after-response"),
        (&request["tests"], "tests"),
    ] {
        if let Some(code) = code.as_str().filter(|code| !code.trim().is_empty()) {
            scripts.push(json!({ "type": kind, "code": code }));
        }
    }
    let actions: Vec<Value> = list_of(&request["vars"], "res")
        .iter()
        .map(|row| {
            json!({
                "type": "set-variable",
                "selector": { "expression": field_of(row, "value") },
                "variable": { "name": field_of(row, "name"), "scope": "runtime" },
                "disabled": row["enabled"] == Value::Bool(false),
            })
        })
        .collect();
    let assertions: Vec<Value> = list_of(request, "assertions")
        .iter()
        .map(|row| {
            let written = field_of(row, "value");
            let (operator, value) = assert::split(&written);
            json!({
                "expression": field_of(row, "name"),
                "operator": operator,
                "value": value,
                "disabled": row["enabled"] == Value::Bool(false),
            })
        })
        .collect();
    json!({
        "variables": rows(list_of(&request["vars"], "req")),
        "scripts": scripts,
        "actions": actions,
        "assertions": assertions,
    })
}
