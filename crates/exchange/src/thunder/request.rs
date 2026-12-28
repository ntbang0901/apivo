use s1post_store::{AuthDoc, BodyDoc, BodyKind, Field, PartDoc, PartKind, RequestDoc, Scripts};
use serde_json::Value;

use super::{
    chain::{self, Ids},
    tests_table,
};
use crate::{
    Bundle,
    foreign::{self, field_of, list_of, no_auth},
    script::{Dialect, translate_scripts},
};

/// A `[{name, value, isDisabled}]` table.
pub(super) fn rows(value: &Value, key: &str) -> Vec<Field> {
    list_of(value, key)
        .iter()
        .map(|row| Field {
            name: field_of(row, "name"),
            value: Some(field_of(row, "value")),
            enabled: row["isDisabled"] != Value::Bool(true),
            ..Field::default()
        })
        .filter(|field| !field.name.is_empty())
        .collect()
}

pub(super) fn read(
    raw: &Value,
    base: &str,
    ids: &Ids,
    at: &str,
    bundle: &mut Bundle,
) -> Option<RequestDoc> {
    let url = under(base, raw.get("url")?.as_str()?);
    let mut doc = foreign::request_to(&field_of(raw, "name"), &field_of(raw, "method"), &url);
    let params = list_of(raw, "params");
    if !params.is_empty() {
        let (path, query): (Vec<&Value>, Vec<&Value>) = params
            .iter()
            .partition(|row| row["isPath"] == Value::Bool(true));
        let table =
            |rows_of: Vec<&Value>| rows(&serde_json::json!({ "params": rows_of }), "params");
        // The params table is more complete than what follows `?`, since it has the disabled rows too.
        if !query.is_empty() {
            doc.params = table(query);
        }
        doc.path_params = table(path);
    }
    doc.headers = rows(raw, "headers");
    doc.description = field_of(raw, "docs");
    doc.auth = auth(&raw["auth"], at, bundle);
    doc.body = body(&raw["body"]);
    doc.scripts = scripts(raw, ids, false, at, bundle);
    tests_table::add(list_of(raw, "tests"), at, &mut doc.scripts, bundle);
    Some(doc)
}

/// The short address that follows "Base URL" in the collection settings.
fn under(base: &str, url: &str) -> String {
    let is_full = url.contains("://") || url.starts_with("{{");
    if base.is_empty() || url.is_empty() || is_full {
        return url.to_owned();
    }
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        url.trim_start_matches('/')
    )
}

pub(super) fn scripts(
    value: &Value,
    ids: &Ids,
    is_shared: bool,
    at: &str,
    bundle: &mut Bundle,
) -> Scripts {
    let mut scripts = Scripts {
        before_request: code(&value["preReq"], at, bundle),
        after_response: code(&value["postReq"], at, bundle),
    };
    translate_scripts(&mut scripts, Dialect::Thunder, at, bundle);
    // Added after translation: these statements are already `pm`.
    let calls = chain::lines(&value["preReq"], ids, is_shared, at, bundle);
    if !calls.is_empty() {
        let own = std::mem::take(&mut scripts.before_request);
        let mut lines = calls.join("\n");
        if !own.is_empty() {
            lines.push('\n');
            lines.push_str(&own);
        }
        scripts.before_request = lines;
    }
    scripts
}

/// Scripts are in `inlineScripts: [{ "script": ["line", …] }]`.
fn code(holder: &Value, at: &str, bundle: &mut Bundle) -> String {
    if let Value::String(text) = holder {
        return text.clone();
    }
    let mut blocks = vec![];
    for (key, value) in holder.as_object().into_iter().flatten() {
        match key.as_str() {
            "runRequests" => {}
            "inlineScripts" | "script" => blocks.extend(blocks_of(value)),
            key => {
                let is_empty = value.as_array().is_some_and(Vec::is_empty)
                    || value.as_str().is_some_and(str::is_empty)
                    || value.is_null();
                if !is_empty {
                    bundle.note(
                        at,
                        format!(
                            "the `{key}` part of the script could not be converted, copy it by hand"
                        ),
                    );
                }
            }
        }
    }
    match &blocks[..] {
        [] => String::new(),
        [only] => only.clone(),
        // Each block has its own scope, so two blocks declaring one name do not break each other.
        many => many
            .iter()
            .map(|block| format!("{{\n{block}\n}}"))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn blocks_of(value: &Value) -> Vec<String> {
    let joined = |lines: &[Value]| {
        let lines: Vec<String> = lines.iter().map(foreign::text_of).collect();
        lines.join("\n").replace('\r', "")
    };
    let block = |one: &Value| match one {
        Value::Object(map) => map
            .get("script")
            .map_or_else(String::new, |script| match script {
                Value::Array(lines) => joined(lines),
                other => foreign::text_of(other),
            }),
        other => foreign::text_of(other),
    };
    let blocks = match value {
        Value::Array(list) if list.iter().any(Value::is_object) => list.iter().map(block).collect(),
        Value::Array(lines) => vec![joined(lines)],
        other => vec![block(other)],
    };
    blocks
        .into_iter()
        .filter(|text| !text.trim().is_empty())
        .collect()
}

/// `None` inherits from the parent.
pub(super) fn auth(value: &Value, at: &str, bundle: &mut Bundle) -> Option<AuthDoc> {
    let kind = field_of(value, "type");
    let found = match kind.as_str() {
        "" | "inherit" => return None,
        "none" => foreign::auth("none", []),
        "bearer" => {
            let token = field_of(value, "bearer");
            match field_of(value, "bearerPrefix").as_str() {
                "" | "Bearer" => foreign::auth("bearer", [("token", token)]),
                prefix => foreign::auth(
                    "apikey",
                    [
                        ("key", "Authorization".to_owned()),
                        ("value", format!("{prefix} {token}")),
                        ("in", "header".to_owned()),
                    ],
                ),
            }
        }
        "basic" | "digest" | "ntlm" => {
            let inner = &value[kind.as_str()];
            foreign::auth(
                &kind,
                [
                    ("username", field_of(inner, "username")),
                    ("password", field_of(inner, "password")),
                ],
            )
        }
        "aws" => {
            let get = |key: &str| field_of(&value["aws"], key);
            foreign::auth(
                "awsv4",
                [
                    ("accessKey", get("accessKey")),
                    ("secretKey", get("secretKey")),
                    ("sessionToken", get("sessionToken")),
                    ("region", get("region")),
                    ("service", get("service")),
                ],
            )
        }
        "oauth2" => {
            let get = |key: &str| field_of(&value["oauth2"], key);
            let grant = match get("grantType").as_str() {
                "password" => "password_credentials".to_owned(),
                "" => "client_credentials".to_owned(),
                other => other.to_owned(),
            };
            foreign::auth(
                "oauth2",
                [
                    ("grant_type", grant),
                    ("accessTokenUrl", get("tokenUrl")),
                    ("authUrl", get("authUrl")),
                    ("redirect_uri", get("callBackUrl")),
                    ("clientId", get("clientId")),
                    ("clientSecret", get("clientSecret")),
                    ("scope", get("scope")),
                    ("username", get("username")),
                    ("password", get("password")),
                    ("headerPrefix", get("headerPrefix")),
                    (
                        "client_authentication",
                        match get("clientAuth").as_str() {
                            "in-body" => "body".to_owned(),
                            "in-header" => "header".to_owned(),
                            _ => String::new(),
                        },
                    ),
                    ("addTokenTo", "header".to_owned()),
                ],
            )
        }
        other => {
            bundle.note(
                at,
                format!(
                    "auth type {other} is not supported, choose another on the Authorization tab"
                ),
            );
            return no_auth();
        }
    };
    Some(found)
}

fn body(value: &Value) -> BodyDoc {
    let raw = |kind: BodyKind| BodyDoc {
        kind,
        text: field_of(value, "raw"),
        ..BodyDoc::default()
    };
    match field_of(value, "type").as_str() {
        "json" => raw(BodyKind::Json),
        "xml" => raw(BodyKind::Xml),
        "text" => raw(BodyKind::Text),
        "formencoded" => BodyDoc {
            kind: BodyKind::Form,
            form: rows(value, "form"),
            ..BodyDoc::default()
        },
        "formdata" => {
            let text = rows(value, "form").into_iter().map(|field| PartDoc {
                name: field.name,
                value: field.value.unwrap_or_default(),
                enabled: field.enabled,
                ..PartDoc::default()
            });
            let files = rows(value, "files").into_iter().map(|field| PartDoc {
                name: field.name,
                kind: PartKind::File,
                files: field
                    .value
                    .into_iter()
                    .filter(|file| !file.is_empty())
                    .collect(),
                enabled: field.enabled,
                ..PartDoc::default()
            });
            BodyDoc {
                kind: BodyKind::Multipart,
                parts: text.chain(files).collect(),
                ..BodyDoc::default()
            }
        }
        "graphql" => BodyDoc {
            kind: BodyKind::GraphQl,
            query: field_of(&value["graphql"], "query"),
            variables: field_of(&value["graphql"], "variables"),
            ..BodyDoc::default()
        },
        "binary" => BodyDoc {
            kind: BodyKind::File,
            file: field_of(value, "binary"),
            ..BodyDoc::default()
        },
        _ => BodyDoc::default(),
    }
}
