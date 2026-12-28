use s1post_core::APP_NAME;
use s1post_store::{
    BodyDoc, BodyKind, ExampleDoc, ExampleRequest, ExampleResponse, Field, PartDoc, PartKind,
    RequestDoc, Scripts, new_id,
};
use serde_json::Value;

use super::auth;
use crate::{
    Bundle,
    foreign::{self, field_of, flag_of, list_of},
    script::{Dialect, translate_scripts},
};

pub(super) fn read(request: &Value, at: &str, bundle: &mut Bundle) -> RequestDoc {
    let mut doc = foreign::request_to(
        &field_of(request, "name"),
        &field_of(request, "method"),
        &field_of(request, "url"),
    );
    doc.params.extend(rows(request, "parameters"));
    doc.path_params = rows(request, "pathParameters");
    doc.headers = headers(request);
    doc.description = field_of(request, "description");
    doc.auth = auth::read(&request["authentication"], at, bundle);
    doc.body = body(&request["body"], &mut doc.headers);
    doc.scripts = Scripts {
        before_request: field_of(request, "preRequestScript"),
        after_response: field_of(request, "afterResponseScript"),
    };
    translate_scripts(&mut doc.scripts, Dialect::Insomnia, at, bundle);
    settings(request, &mut doc);
    if flag_of(request, "renderRequestBody") == Some(false) && doc.body.text.contains("{{") {
        bundle.note(
            at,
            format!(
                "Insomnia does not replace variables in this request's body, but {APP_NAME} does"
            ),
        );
    }
    doc.examples = list_of(request, "examples").iter().map(example).collect();
    doc
}

pub(super) fn headers(value: &Value) -> Vec<Field> {
    rows(value, "headers")
}

/// Insomnia's `[{name, value, disabled, description}]` table.
fn rows(value: &Value, key: &str) -> Vec<Field> {
    list_of(value, key)
        .iter()
        .map(|row| Field {
            name: field_of(row, "name"),
            value: Some(field_of(row, "value")),
            description: field_of(row, "description"),
            enabled: flag_of(row, "disabled") != Some(true),
        })
        .filter(|field| !field.name.is_empty() || field.value.as_deref() != Some(""))
        .collect()
}

fn body(body: &Value, headers: &mut Vec<Field>) -> BodyDoc {
    let mime = field_of(body, "mimeType");
    let text = field_of(body, "text");
    let params = list_of(body, "params");
    let file = field_of(body, "fileName");
    let is = |name: &str| mime.eq_ignore_ascii_case(name);
    let mut doc = BodyDoc::default();
    if is("application/x-www-form-urlencoded") {
        doc.kind = BodyKind::Form;
        doc.form = rows(body, "params");
    } else if is("multipart/form-data") {
        doc.kind = BodyKind::Multipart;
        doc.parts = params.iter().map(part).collect();
    } else if is("application/graphql") {
        doc.kind = BodyKind::GraphQl;
        let parsed: Option<Value> = serde_json::from_str(&text).ok();
        match parsed.filter(|value| value.get("query").is_some()) {
            Some(value) => {
                doc.query = field_of(&value, "query");
                doc.operation_name = field_of(&value, "operationName");
                doc.variables = match &value["variables"] {
                    Value::Null => String::new(),
                    Value::String(text) => text.clone(),
                    value => serde_json::to_string_pretty(value).unwrap_or_default(),
                };
            }
            None => doc.query = text,
        }
    } else if !file.is_empty() {
        doc.kind = BodyKind::File;
        doc.file = file;
    } else if !text.is_empty() {
        doc.kind = foreign::text_kind(&mime);
        doc.text = text;
    }
    // The app sets the multipart boundary when sending.
    if matches!(doc.kind, BodyKind::Multipart) {
        headers.retain(|header| !header.name.eq_ignore_ascii_case("content-type"));
    }
    doc
}

fn part(param: &Value) -> PartDoc {
    let is_file = field_of(param, "type") == "file";
    PartDoc {
        name: field_of(param, "name"),
        kind: match is_file {
            true => PartKind::File,
            false => PartKind::Text,
        },
        value: match is_file {
            true => String::new(),
            false => field_of(param, "value"),
        },
        files: Some(field_of(param, "fileName"))
            .filter(|file| is_file && !file.is_empty())
            .into_iter()
            .collect(),
        description: field_of(param, "description"),
        enabled: flag_of(param, "disabled") != Some(true),
        ..PartDoc::default()
    }
}

fn settings(request: &Value, doc: &mut RequestDoc) {
    let settings = &mut doc.settings;
    settings.follow_redirects = match field_of(request, "settingFollowRedirects").as_str() {
        "off" => Some(false),
        "on" => Some(true),
        _ => None,
    };
    let off = |key: &str| (flag_of(request, key) == Some(false)).then_some(false);
    settings.use_cookies = off("settingSendCookies").or_else(|| off("settingStoreCookies"));
    settings.encode_url = off("settingEncodeUrl");
    if flag_of(request, "disableUserAgentHeader") == Some(true) {
        settings.hidden_headers = vec!["user-agent".to_owned()];
    }
}

/// Examples saved with a request in v5 files.
fn example(example: &Value) -> ExampleDoc {
    let request = &example["request"];
    let response = &example["response"];
    let (url, params) = foreign::split_url(&field_of(request, "url"));
    let status = response["statusCode"].as_u64().unwrap_or(0);
    ExampleDoc {
        id: new_id(),
        name: field_of(example, "name"),
        request: Some(ExampleRequest {
            method: field_of(request, "method"),
            url,
            params: params
                .into_iter()
                .chain(rows(request, "parameters"))
                .collect(),
            headers: headers(request),
            ..ExampleRequest::default()
        }),
        response: ExampleResponse {
            status: u16::try_from(status).unwrap_or(0),
            reason: field_of(response, "statusMessage"),
            headers: rows(response, "headers"),
            body: field_of(response, "body"),
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    }
}
