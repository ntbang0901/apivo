//! A collection seen as a specification: each request is an operation, its saved examples the responses.

use s1post_model::UrlDef;
use s1post_spec::{ApiOperation, ApiReply};
use s1post_store::{AuthDoc, BodyKind, Doc, ExampleDoc, RequestDoc, Tree, Workspace};
use serde_json::{Map, Value, json};

/// A path segment: variables and literal numbers all become `:name`.
fn segment(text: &str, taken: &mut Vec<String>) -> String {
    let name = if let Some(name) = text.strip_prefix(':') {
        Some(name)
    } else if let Some(inside) = text
        .strip_prefix("{{")
        .and_then(|rest| rest.strip_suffix("}}"))
    {
        Some(inside)
    } else if text.contains("{{") || is_id(text) {
        Some("id")
    } else {
        None
    };
    let Some(name) = name else {
        return text.to_owned();
    };
    let mut name: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        name = "id".into();
    }
    let base = name.clone();
    let mut number = 2;
    while taken.contains(&name) {
        name = format!("{base}{number}");
        number += 1;
    }
    taken.push(name.clone());
    format!(":{name}")
}

/// A number or a UUID.
fn is_id(text: &str) -> bool {
    let is_number = !text.is_empty() && text.bytes().all(|one| one.is_ascii_digit());
    let groups: Vec<&str> = text.split('-').collect();
    let is_uuid = groups.iter().map(|one| one.len()).eq([8, 4, 4, 4, 12])
        && groups
            .iter()
            .all(|one| one.bytes().all(|one| one.is_ascii_hexdigit()));
    is_number || is_uuid
}

fn path(url: &str) -> String {
    let mut taken = vec![];
    let segments = UrlDef::parse(url).path.unwrap_or_default();
    let kept = segments.iter().filter(|one| !one.is_empty());
    let kept: Vec<String> = kept.map(|one| segment(one, &mut taken)).collect();
    format!("/{}", kept.join("/"))
}

/// A schema guessed from a sample value: the type of each field, and every field in the sample is required.
fn inferred(value: &Value) -> Value {
    match value {
        Value::Null => json!({}),
        Value::Bool(_) => json!({ "type": "boolean" }),
        Value::Number(_) => json!({ "type": "number" }),
        Value::String(text) if text.contains("{{") => json!({}),
        Value::String(_) => json!({ "type": "string" }),
        Value::Array(list) => {
            let items = list.first().map_or_else(|| json!({}), inferred);
            json!({ "type": "array", "items": items })
        }
        Value::Object(fields) => {
            let properties: Map<String, Value> = fields
                .iter()
                .map(|(name, one)| (name.clone(), inferred(one)))
                .collect();
            let required: Vec<&String> = fields.keys().collect();
            json!({ "type": "object", "required": required, "properties": properties })
        }
    }
}

fn reply(saved: &ExampleDoc) -> Option<ApiReply> {
    let response = &saved.response;
    let status = if response.status == 0 {
        200
    } else {
        response.status
    };
    let header = response
        .headers
        .iter()
        .find(|one| one.enabled && one.name.eq_ignore_ascii_case("content-type"))
        .and_then(|one| one.value.as_deref());
    // Images and files cannot be written into code.
    if response.base64 {
        return None;
    }
    let parsed: Option<Value> = serde_json::from_str(&response.body).ok();
    let media = match header {
        _ if response.body.is_empty() => String::new(),
        Some(header) => header
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned(),
        None if parsed.is_some() => "application/json".into(),
        None => "text/plain".into(),
    };
    let is_json = media.ends_with("json");
    let sample = match parsed {
        Some(value) if is_json => value,
        _ if response.body.is_empty() => Value::Null,
        _ => Value::from(response.body.clone()),
    };
    Some(ApiReply {
        status,
        schema: is_json.then(|| inferred(&sample)),
        media,
        sample,
        is_example: true,
    })
}

fn operation(request: &RequestDoc, auth: Option<&AuthDoc>) -> ApiOperation {
    let method = request.method.trim().to_ascii_uppercase();
    let method = if method.is_empty() {
        "GET".into()
    } else {
        method
    };
    let body = (request.body.kind == BodyKind::Json)
        .then(|| serde_json::from_str::<Value>(&request.body.text).ok())
        .flatten()
        .map(|value| inferred(&value));
    let mut replies: Vec<ApiReply> = request.examples.iter().filter_map(reply).collect();
    replies.sort_by_key(|one| one.status);
    ApiOperation {
        path: path(&request.url),
        name: request.name.clone(),
        needs_auth: auth.is_some_and(|auth| !matches!(auth.kind.as_str(), "" | "none")),
        keys: auth
            .filter(|auth| auth.kind == "apikey")
            .and_then(|auth| auth.params.get("key"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .into_iter()
            .collect(),
        body,
        replies,
        method,
    }
}

fn walk(tree: &Tree, inherited: Option<&AuthDoc>, found: &mut Vec<ApiOperation>) {
    let own = match tree.doc.as_ref() {
        Doc::Collection(one) => one.auth.as_ref(),
        Doc::Folder(one) => one.auth.as_ref(),
        Doc::Request(request) => {
            let auth = request.auth.as_ref().or(inherited);
            let one = operation(request, auth);
            // Two requests on the same address are usually two cases of one operation.
            match found
                .iter_mut()
                .find(|other| other.method == one.method && other.path == one.path)
            {
                Some(other) => {
                    other.replies.extend(one.replies);
                    other.replies.sort_by_key(|one| one.status);
                    other.body = other.body.take().or(one.body);
                }
                None => found.push(one),
            }
            None
        }
        _ => None,
    };
    let auth = own.or(inherited);
    for child in &tree.children {
        walk(child, auth, found);
    }
}

pub fn tree_operations(tree: &Tree) -> Vec<ApiOperation> {
    let mut found = vec![];
    walk(tree, None, &mut found);
    found
}

pub fn collection_operations(files: &Workspace, collection: &str) -> Vec<ApiOperation> {
    let is_read = files
        .get(collection)
        .is_ok_and(|entry| entry.problem.is_none());
    let tree = is_read.then(|| files.tree(collection).ok()).flatten();
    tree.map_or_else(Vec::new, |tree| tree_operations(&tree))
}
