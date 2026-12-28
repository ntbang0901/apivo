//! An item as JSON with every key present, so programs reading it need not guess.

use s1post_runner::Redactor;
use s1post_shared::search::auth;
use s1post_store::{AuthDoc, BodyDoc, BodyKind, Field, PartKind, RequestDoc};
use serde_json::{Map, Value, json};

/// Masks values that look like secrets, unless the user asks to see them.
pub fn mask(show: bool) -> Redactor {
    match show {
        true => Redactor::off(),
        false => Redactor::new(),
    }
}

pub fn fields(mask: &Redactor, fields: &[Field]) -> Value {
    let all = fields.iter().map(|field| {
        let value = field.value.as_deref();
        json!({
            "name": field.name,
            "value": value.map(|value| shown(mask, &field.name, value)),
            "enabled": field.enabled,
            "description": field.description,
        })
    });
    all.collect()
}

/// Only `{{variables}}` gives nothing away.
fn shown(mask: &Redactor, name: &str, value: &str) -> String {
    let template = value.trim().starts_with("{{") && value.trim().ends_with("}}");
    match template {
        true => value.to_owned(),
        false => mask.field(name, value),
    }
}

pub fn auth(mask: &Redactor, auth_doc: Option<&AuthDoc>) -> Value {
    let Some(doc) = auth_doc else {
        return Value::Null;
    };
    let params: Map<String, Value> = doc
        .params
        .iter()
        .map(|(name, value)| {
            let value = match value.as_str() {
                Some(text) if !mask.is_off() && auth::is_secret(name) && !text.contains("{{") => {
                    Value::from(s1post_runner::MASK)
                }
                _ => mask.value(value.clone()),
            };
            (name.clone(), value)
        })
        .collect();
    json!({"type": doc.kind, "params": params})
}

pub fn body(mask: &Redactor, body: &BodyDoc) -> Value {
    let kind = json!(body.kind);
    let mut all = json!({"type": kind});
    match body.kind {
        BodyKind::None => {}
        BodyKind::Json | BodyKind::Xml | BodyKind::Html | BodyKind::JavaScript | BodyKind::Text => {
            all["text"] = json!(mask.body(&body.text))
        }
        BodyKind::Form => all["form"] = fields(mask, &body.form),
        BodyKind::File => all["file"] = json!(body.file),
        BodyKind::GraphQl => {
            all["query"] = json!(mask.body(&body.query));
            all["variables"] = json!(mask.body(&body.variables));
            all["operationName"] = json!(body.operation_name);
        }
        BodyKind::Multipart => {
            all["parts"] = body
                .parts
                .iter()
                .map(|part| {
                    let file = part.kind == PartKind::File;
                    json!({
                        "name": part.name,
                        "type": if file { "file" } else { "text" },
                        "value": (!file).then(|| shown(mask, &part.name, &part.value)),
                        "files": if file { part.files.clone() } else { vec![] },
                        "enabled": part.enabled,
                    })
                })
                .collect();
        }
    }
    all
}

pub fn request(mask: &Redactor, doc: &RequestDoc) -> Map<String, Value> {
    let examples: Vec<Value> = doc
        .examples
        .iter()
        .map(|one| json!({"id": one.id, "name": one.name, "status": one.response.status}))
        .collect();
    let all = json!({
        "method": doc.method,
        "url": mask.url(&doc.url),
        "params": fields(mask, &doc.params),
        "pathParams": fields(mask, &doc.path_params),
        "headers": fields(mask, &doc.headers),
        "auth": auth(mask, doc.auth.as_ref()),
        "body": body(mask, &doc.body),
        "scripts": {
            "beforeRequest": mask.text(&doc.scripts.before_request),
            "afterResponse": mask.text(&doc.scripts.after_response),
        },
        "description": mask.text(&doc.description),
        "tags": doc.tags,
        "examples": examples,
    });
    match all {
        Value::Object(all) => all,
        _ => Map::new(),
    }
}
