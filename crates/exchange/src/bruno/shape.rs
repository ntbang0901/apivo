//! Turn Bru blocks into the OpenCollection shape, so Bruno's three storage formats are built the same way.

use serde_json::{Map, Value, json};

use super::{
    assert,
    bru::{Block, Content, Entry},
};

struct Blocks<'a>(&'a [Block]);

impl<'a> Blocks<'a> {
    fn entries(&self, name: &str) -> &'a [Entry] {
        let found = self.0.iter().find(|block| block.name == name);
        match found.map(|block| &block.content) {
            Some(Content::Entries(entries)) => entries,
            _ => &[],
        }
    }

    fn text(&self, name: &str) -> &'a str {
        let found = self.0.iter().find(|block| block.name == name);
        match found.map(|block| &block.content) {
            Some(Content::Text(text)) => text,
            _ => "",
        }
    }

    fn value(&self, block: &str, key: &str) -> &'a str {
        let entry = self.entries(block).iter().find(|entry| entry.name == key);
        entry.map_or("", |entry| entry.value.as_str())
    }

    /// A `[{name, value, disabled, description}]` table.
    fn rows(&self, block: &str) -> Vec<Value> {
        let row = |entry: &Entry| {
            json!({
                "name": entry.name,
                "value": entry.value,
                "disabled": !entry.enabled,
                "description": entry.description,
            })
        };
        self.entries(block).iter().map(row).collect()
    }
}

const METHODS: [&str; 10] = [
    "get", "post", "put", "delete", "patch", "options", "head", "connect", "trace", "http",
];

/// A request file.
pub(super) fn request(blocks: &[Block]) -> Value {
    let found = Blocks(blocks);
    let block = METHODS
        .iter()
        .find(|method| !found.entries(method).is_empty())
        .copied()
        .unwrap_or("get");
    let method = match block {
        "http" => found.value("http", "method").to_uppercase(),
        method => method.to_uppercase(),
    };
    let mut params: Vec<Value> = vec![];
    for (block, kind) in [
        ("params:query", "query"),
        ("query", "query"),
        ("params:path", "path"),
    ] {
        for mut row in found.rows(block) {
            row["type"] = kind.into();
            params.push(row);
        }
    }
    // The address already contains the enabled params, so drop that part to avoid sending them twice.
    let mut url = found.value(block, "url");
    if params.iter().any(|row| row["type"] == "query") {
        url = url.split('?').next().unwrap_or(url);
    }
    let kind = found.value("meta", "type");
    if kind == "grpc" {
        return json!({ "info": info(&found) });
    }
    if kind == "ws" {
        return socket(&found);
    }
    let is_graphql = kind == "graphql";
    let http = json!({
        "method": method,
        "url": url,
        "headers": found.rows("headers"),
        "params": params,
        "body": if is_graphql {
            json!({
                "query": found.text("body:graphql"),
                "variables": found.text("body:graphql:vars"),
            })
        } else {
            body(&found, found.value(block, "body"))
        },
        "auth": auth(&found, found.value(block, "auth")),
    });
    let mut document = json!({
        "info": info(&found),
        "runtime": runtime(&found),
        "settings": settings(&found),
        "docs": found.text("docs"),
    });
    document[if is_graphql { "graphql" } else { "http" }] = http;
    document
}

/// Each `body:ws` block is one message.
fn socket(found: &Blocks) -> Value {
    let messages: Vec<Value> = found
        .0
        .iter()
        .filter(|block| block.name == "body:ws")
        .map(|block| {
            let one = Blocks(std::slice::from_ref(block));
            let field = |key| one.value("body:ws", key);
            json!({
                "title": field("name"),
                "message": { "type": field("type"), "data": field("content") },
            })
        })
        .collect();
    json!({
        "info": info(found),
        "websocket": {
            "url": found.value("ws", "url"),
            "headers": found.rows("headers"),
            "auth": auth(found, found.value("ws", "auth")),
            "message": messages,
        },
        "runtime": runtime(found),
        "docs": found.text("docs"),
    })
}

/// `collection.bru` and `folder.bru`.
pub(super) fn group(blocks: &[Block]) -> Value {
    let found = Blocks(blocks);
    let runtime = runtime(&found);
    json!({
        "info": info(&found),
        "request": {
            "headers": found.rows("headers"),
            "auth": auth(&found, found.value("auth", "mode")),
            "variables": runtime["variables"].clone(),
            "scripts": runtime["scripts"].clone(),
            "actions": runtime["actions"].clone(),
        },
        "docs": found.text("docs"),
    })
}

pub(super) fn environment(name: &str, blocks: &[Block]) -> Value {
    let found = Blocks(blocks);
    let mut variables = found.rows("vars");
    for block in blocks.iter().filter(|block| block.name == "vars:secret") {
        if let Content::List(names) = &block.content {
            variables.extend(names.iter().map(|name| {
                let (off, name) = match name.strip_prefix('~') {
                    Some(name) => (true, name),
                    None => (false, name.as_str()),
                };
                json!({ "secret": true, "name": name, "disabled": off })
            }));
        }
    }
    json!({ "name": name, "variables": variables, "color": found.value("color", "color") })
}

fn info(found: &Blocks) -> Value {
    let mut info = Map::new();
    for key in ["name", "type"] {
        info.insert(key.into(), found.value("meta", key).into());
    }
    if let Ok(seq) = found.value("meta", "seq").parse::<f64>() {
        info.insert("seq".into(), seq.into());
    }
    info.into()
}

fn body(found: &Blocks, mode: &str) -> Value {
    let raw = |kind: &str, block: &str| {
        let text = match found.text(block) {
            "" => found.text("body"),
            text => text,
        };
        json!({ "type": kind, "data": text })
    };
    match mode {
        "json" => raw("json", "body:json"),
        "text" => raw("text", "body:text"),
        "xml" => raw("xml", "body:xml"),
        "sparql" => raw("sparql", "body:sparql"),
        "formUrlEncoded" | "form-urlencoded" => {
            json!({ "type": "form-urlencoded", "data": found.rows("body:form-urlencoded") })
        }
        "multipartForm" | "multipart-form" => {
            let parts: Vec<Value> = found
                .entries("body:multipart-form")
                .iter()
                .map(|entry| {
                    let (value, content_type) = annotated(&entry.value, "@contentType(");
                    let (value, file) = match value.strip_prefix("@file(") {
                        Some(path) => (path.strip_suffix(')').unwrap_or(path).to_owned(), true),
                        None => (value, false),
                    };
                    json!({
                        "name": entry.name,
                        "type": if file { "file" } else { "text" },
                        "value": if file { json!(value.split('|').collect::<Vec<_>>()) } else { value.into() },
                        "contentType": content_type,
                        "disabled": !entry.enabled,
                        "description": entry.description,
                    })
                })
                .collect();
            json!({ "type": "multipart-form", "data": parts })
        }
        "file" => {
            let files: Vec<Value> = found
                .entries("body:file")
                .iter()
                .map(|entry| {
                    let (value, content_type) = annotated(&entry.value, "@contentType(");
                    let path = value.strip_prefix("@file(").unwrap_or(&value);
                    json!({
                        "filePath": path.strip_suffix(')').unwrap_or(path),
                        "contentType": content_type,
                        "selected": entry.enabled,
                    })
                })
                .collect();
            json!({ "type": "file", "data": files })
        }
        _ => Value::Null,
    }
}

/// Split off a trailing `@contentType(…)`.
fn annotated(value: &str, key: &str) -> (String, String) {
    match value.split_once(key) {
        Some((value, rest)) => (
            value.trim().to_owned(),
            rest.trim_end().trim_end_matches(')').to_owned(),
        ),
        None => (value.trim().to_owned(), String::new()),
    }
}

fn auth(found: &Blocks, mode: &str) -> Value {
    let block = format!("auth:{mode}");
    let get = |key: &str| found.value(&block, key);
    match mode {
        "" | "inherit" => "inherit".into(),
        "oauth2" => {
            let flow = match get("grant_type") {
                "password" => "resource_owner_password_credentials",
                flow => flow,
            };
            let placement = match get("token_placement") {
                "url" | "query" => json!({ "query": get("token_query_key") }),
                _ => json!({ "header": get("token_header_prefix") }),
            };
            let extra = found
                .0
                .iter()
                .any(|block| block.name.starts_with("auth:oauth2:additional_params:"));
            json!({
                "type": "oauth2",
                "flow": flow,
                "accessTokenUrl": get("access_token_url"),
                "refreshTokenUrl": get("refresh_token_url"),
                "authorizationUrl": get("authorization_url"),
                "callbackUrl": get("callback_url"),
                "scope": get("scope"),
                "state": get("state"),
                "credentials": {
                    "clientId": get("client_id"),
                    "clientSecret": get("client_secret"),
                    "placement": get("credentials_placement"),
                },
                "resourceOwner": { "username": get("username"), "password": get("password") },
                "pkce": { "disabled": get("pkce") != "true" },
                "tokenConfig": { "placement": placement },
                "additionalParameters": extra,
            })
        }
        mode => {
            let mut map = Map::new();
            map.insert("type".into(), mode.into());
            for entry in found.entries(&block) {
                map.insert(entry.name.clone(), entry.value.clone().into());
            }
            // The name in a Bru file differs from the one in OpenCollection.
            for (from, to) in [
                ("consumer_key", "consumerKey"),
                ("consumer_secret", "consumerSecret"),
                ("access_token", "accessToken"),
                ("token_secret", "accessTokenSecret"),
                ("access_token_secret", "accessTokenSecret"),
                ("signature_method", "signatureMethod"),
                ("callback_url", "callbackUrl"),
                ("private_key", "privateKey"),
                ("session_token", "sessionToken"),
            ] {
                if let Some(value) = map.remove(from) {
                    map.insert(to.into(), value);
                }
            }
            map.into()
        }
    }
}

fn runtime(found: &Blocks) -> Value {
    let mut scripts = vec![];
    for (block, kind) in [
        ("script:pre-request", "before-request"),
        ("script:post-response", "after-response"),
        ("tests", "tests"),
    ] {
        let code = found.text(block);
        if !code.trim().is_empty() {
            scripts.push(json!({ "type": kind, "code": code }));
        }
    }
    let actions: Vec<Value> = found
        .entries("vars:post-response")
        .iter()
        .map(|entry| {
            json!({
                "type": "set-variable",
                "selector": { "expression": entry.value },
                "variable": { "name": entry.name, "scope": "runtime" },
                "disabled": !entry.enabled,
            })
        })
        .collect();
    let assertions: Vec<Value> = found
        .entries("assert")
        .iter()
        .map(|entry| {
            let (operator, value) = assert::split(&entry.value);
            json!({
                "expression": entry.name,
                "operator": operator,
                "value": value,
                "disabled": !entry.enabled,
            })
        })
        .collect();
    let variables: Vec<Value> = found
        .rows("vars:pre-request")
        .into_iter()
        .chain(found.rows("vars"))
        .collect();
    json!({
        "variables": variables,
        "scripts": scripts,
        "actions": actions,
        "assertions": assertions,
    })
}

fn settings(found: &Blocks) -> Value {
    let mut settings = Map::new();
    for entry in found.entries("settings") {
        let value = match entry.value.as_str() {
            "true" => true.into(),
            "false" => false.into(),
            text => text
                .parse::<u64>()
                .map_or_else(|_| text.into(), Value::from),
        };
        settings.insert(entry.name.clone(), value);
    }
    settings.into()
}
