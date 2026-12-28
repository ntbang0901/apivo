use s1post_store::{
    BodyDoc, BodyKind, ExampleDoc, ExampleRequest, ExampleResponse, Field, PartDoc, PartKind,
    RequestDoc, SavedBody, Scripts, Tree, new_id,
};
use serde_json::Value;

use super::{assert, auth, build::Build};
use crate::{
    Bundle,
    foreign::{self, Sample, field_of, list_of, quote},
    script::{Dialect, translate_expression, with_helpers},
};

/// `details` is the `websocket` entry of `item`. A message is written alone, or as named variants.
pub(super) fn socket(item: &Value, details: &Value, at: &str, build: &mut Build) -> Tree {
    let mut doc = foreign::request_to(
        &field_of(&item["info"], "name"),
        "GET",
        &field_of(details, "url"),
    );
    doc.headers = rows(details, "headers");
    doc.auth = auth::read(&details["auth"], at, build.bundle);
    doc.description = text(&item["docs"]);
    doc.tags = tags(item);
    let scripts = build.scripts(&item["runtime"], at);
    if !scripts.before_request.is_empty() || !scripts.after_response.is_empty() {
        let lost = "WebSocket has no scripts, so the scripts were left out";
        build.bundle.note(at, lost);
    }
    let message = &details["message"];
    let variants = match message {
        Value::Array(list) => list.iter().collect(),
        one => vec![one],
    };
    let samples = variants
        .into_iter()
        .map(|variant| {
            let written = variant.get("message").unwrap_or(variant);
            Sample {
                name: field_of(variant, "title"),
                mime: field_of(written, "type"),
                text: field_of(written, "data"),
            }
        })
        .collect();
    foreign::socket(doc, samples)
}

/// `None` when this is not an HTTP or GraphQL request.
pub(super) fn read(item: &Value, at: &str, build: &mut Build) -> Option<RequestDoc> {
    let (details, is_graphql) = match (item.get("http"), item.get("graphql")) {
        (Some(http), _) => (http, false),
        (None, Some(graphql)) => (graphql, true),
        (None, None) => return None,
    };
    let mut doc = foreign::request_to(
        &field_of(&item["info"], "name"),
        &field_of(details, "method"),
        &field_of(details, "url"),
    );
    let params = list_of(details, "params");
    let of_kind = |kind: &str| {
        params
            .iter()
            .filter(|row| (field_of(row, "type") == "path") == (kind == "path"))
            .map(row)
            .collect::<Vec<_>>()
    };
    if !params.is_empty() {
        let written = of_kind("query");
        if !written.is_empty() {
            doc.params = written;
        }
        doc.path_params = of_kind("path");
    }
    doc.headers = rows(details, "headers");
    doc.auth = auth::read(&details["auth"], at, build.bundle);
    bodies(&details["body"], is_graphql, &mut doc);
    let runtime = &item["runtime"];
    doc.description = text(&item["docs"]);
    if doc.description.is_empty() {
        doc.description = text(&item["info"]["description"]);
    }
    doc.tags = tags(item);
    doc.scripts = build.scripts(runtime, at);
    add_variables(runtime, &mut doc.scripts, build);
    assert::add(
        list_of(runtime, "assertions"),
        at,
        &mut doc.scripts,
        build.bundle,
    );
    settings(&item["settings"], &mut doc);
    doc.examples = list_of(item, "examples").iter().map(example).collect();
    Some(doc)
}

/// Description and docs written as a string, or `{content, type}`.
pub(super) fn text(value: &Value) -> String {
    match value {
        Value::Object(map) => map
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        value => foreign::text_of(value),
    }
}

fn tags(item: &Value) -> Vec<String> {
    list_of(&item["info"], "tags")
        .iter()
        .map(text)
        .filter(|tag| !tag.is_empty())
        .collect()
}

fn row(row: &Value) -> Field {
    Field {
        name: field_of(row, "name"),
        value: Some(field_of(row, "value")),
        description: text(&row["description"]),
        enabled: row["disabled"] != Value::Bool(true),
    }
}

pub(super) fn rows(value: &Value, key: &str) -> Vec<Field> {
    list_of(value, key)
        .iter()
        .map(row)
        .filter(|field| !field.name.is_empty())
        .collect()
}

/// A body may be one, or several named ones to switch between.
fn bodies(body: &Value, is_graphql: bool, doc: &mut RequestDoc) {
    let read = |body: &Value| match is_graphql {
        true => BodyDoc {
            kind: BodyKind::GraphQl,
            query: field_of(body, "query"),
            variables: field_of(body, "variables"),
            ..BodyDoc::default()
        },
        false => content(body),
    };
    let Value::Array(variants) = body else {
        doc.body = read(body);
        return;
    };
    let chosen = variants
        .iter()
        .position(|one| one["selected"] == Value::Bool(true))
        .unwrap_or(0);
    for (index, variant) in variants.iter().enumerate() {
        let body = read(&variant["body"]);
        if index == chosen {
            doc.body = body.clone();
        }
        doc.saved_bodies.push(SavedBody {
            name: field_of(variant, "title"),
            body,
        });
    }
}

fn content(body: &Value) -> BodyDoc {
    let kind = field_of(body, "type");
    let data = &body["data"];
    let entries = data.as_array().map_or(&[][..], Vec::as_slice);
    let raw = |kind: BodyKind| BodyDoc {
        kind,
        text: foreign::text_of(data),
        ..BodyDoc::default()
    };
    match kind.as_str() {
        "json" => raw(BodyKind::Json),
        "xml" => raw(BodyKind::Xml),
        "text" | "sparql" => raw(BodyKind::Text),
        "form-urlencoded" => BodyDoc {
            kind: BodyKind::Form,
            form: entries.iter().map(row).collect(),
            ..BodyDoc::default()
        },
        "multipart-form" => BodyDoc {
            kind: BodyKind::Multipart,
            parts: entries.iter().map(part).collect(),
            ..BodyDoc::default()
        },
        "file" => {
            let chosen = entries
                .iter()
                .find(|one| one["selected"] != Value::Bool(false));
            BodyDoc {
                kind: BodyKind::File,
                file: chosen
                    .map(|one| field_of(one, "filePath"))
                    .unwrap_or_default(),
                ..BodyDoc::default()
            }
        }
        _ => BodyDoc::default(),
    }
}

fn part(entry: &Value) -> PartDoc {
    let is_file = field_of(entry, "type") == "file";
    let values: Vec<String> = match &entry["value"] {
        Value::Array(list) => list.iter().map(foreign::text_of).collect(),
        value => vec![foreign::text_of(value)],
    };
    PartDoc {
        name: field_of(entry, "name"),
        kind: match is_file {
            true => PartKind::File,
            false => PartKind::Text,
        },
        value: match is_file {
            true => String::new(),
            false => values.join(""),
        },
        files: match is_file {
            true => values.into_iter().filter(|file| !file.is_empty()).collect(),
            false => vec![],
        },
        content_type: field_of(entry, "contentType"),
        description: text(&entry["description"]),
        enabled: entry["disabled"] != Value::Bool(true),
        ..PartDoc::default()
    }
}

/// Bruno scripts: before sending, after receiving, and the tests block that runs last.
pub(super) fn scripts(value: &Value) -> Scripts {
    let joined = |kinds: &[&str]| {
        let found: Vec<String> = kinds
            .iter()
            .flat_map(|kind| {
                list_of(value, "scripts")
                    .iter()
                    .filter(move |script| field_of(script, "type") == *kind)
                    .map(|script| field_of(script, "code"))
            })
            .filter(|code| !code.trim().is_empty())
            .collect();
        // Bruno runs each block separately, so two blocks declaring the same name must not collide.
        match &found[..] {
            [only] => only.clone(),
            many => many
                .iter()
                .map(|code| format!("{{\n{code}\n}}"))
                .collect::<Vec<_>>()
                .join("\n\n"),
        }
    };
    Scripts {
        before_request: joined(&["before-request"]),
        after_response: joined(&["after-response", "tests"]),
    }
}

fn line(script: &mut String, text: &str) {
    if !script.is_empty() {
        script.push('\n');
    }
    script.push_str(text);
}

/// Request variables are set right before sending.
fn add_variables(value: &Value, scripts: &mut Scripts, build: &mut Build) {
    let mut lines = vec![];
    for row in list_of(value, "variables") {
        if row["disabled"] == Value::Bool(true) {
            continue;
        }
        let name = field_of(row, "name");
        lines.push(foreign::set_before_send(
            &name,
            &field_of(row, "value").into(),
        ));
        if build.is_shared(&name) {
            build.overridden.insert(name);
        }
    }
    foreign::prepend(lines, &mut scripts.before_request);
}

/// `vars:post-response`: take values from the response and store them as variables.
pub(super) fn add_actions(value: &Value, scripts: &mut Scripts) {
    let mut after = String::new();
    for action in list_of(value, "actions") {
        if field_of(action, "type") != "set-variable" || action["disabled"] == Value::Bool(true) {
            continue;
        }
        let expression = field_of(&action["selector"], "expression");
        let name = field_of(&action["variable"], "name");
        let scope = match field_of(&action["variable"], "scope").as_str() {
            "environment" => "pm.environment",
            _ => "pm.collectionVariables",
        };
        let value = translate_expression(&expression, Dialect::Bruno).code;
        line(
            &mut after,
            &format!("{scope}.set({}, {value});", quote(&name)),
        );
    }
    if !after.is_empty() {
        // Placed before the user's script because Bruno reads variables before running scripts.
        let mut joined = with_helpers(&scripts.after_response, after);
        line(&mut joined, &scripts.after_response);
        scripts.after_response = joined.trim_end().to_owned();
    }
}

fn settings(value: &Value, doc: &mut RequestDoc) {
    let settings = &mut doc.settings;
    settings.encode_url = value["encodeUrl"].as_bool().filter(|on| !on);
    settings.follow_redirects = value["followRedirects"].as_bool().filter(|on| !on);
    let number = |key: &str| value[key].as_u64().and_then(|n| u32::try_from(n).ok());
    settings.timeout_ms = number("timeout").filter(|timeout| *timeout > 0);
    settings.max_redirects = number("maxRedirects").filter(|max| *max != 5);
}

fn example(example: &Value) -> ExampleDoc {
    let request = &example["request"];
    let response = &example["response"];
    let (url, params) = foreign::split_url(&field_of(request, "url"));
    ExampleDoc {
        id: new_id(),
        name: field_of(example, "name"),
        request: Some(ExampleRequest {
            method: field_of(request, "method"),
            url,
            params,
            headers: rows(request, "headers"),
            body: content(&request["body"]),
            ..ExampleRequest::default()
        }),
        response: ExampleResponse {
            status: response["status"]
                .as_u64()
                .and_then(|status| u16::try_from(status).ok())
                .unwrap_or(0),
            reason: field_of(response, "statusText"),
            headers: rows(response, "headers"),
            body: field_of(&response["body"], "data"),
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    }
}

/// Faker dynamic variables the app lacks keep their text and are reported to the user.
pub(super) fn check_dynamic(tree: &mut Tree, bundle: &mut Bundle) {
    foreign::each_doc(tree, &mut |at, doc| {
        foreign::each_text(doc, &mut |text| {
            if text.contains("{{$") {
                foreign::rewrite(text, "{{", "}}", &mut |inside| {
                    let name = inside.split('|').next().unwrap_or_default().trim();
                    let is_call = name.contains('(');
                    if name.starts_with('$') && !is_call && s1post_dynamic::generate(name).is_none()
                    {
                        bundle.note(
                            at,
                            format!(
                                "dynamic variable {name} is not supported and was left as text; \
                                 fix it by hand"
                            ),
                        );
                    }
                    None
                });
            }
        });
    });
}
