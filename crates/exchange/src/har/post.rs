//! Request bodies in HAR.

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_store::{BodyDoc, BodyKind, Field, PartDoc, PartKind, RequestDoc};
use serde_json::Value;

use crate::foreign::{self, field_of, list_of};

/// A note when something could not be kept.
pub(super) fn read(data: &Value, doc: &mut RequestDoc) -> Option<&'static str> {
    let mime = field_of(data, "mimeType");
    let kind = mime.split(';').next().unwrap_or_default().trim();
    let mut text = field_of(data, "text");
    if field_of(data, "encoding") == "base64" {
        let bytes = STANDARD.decode(text.trim()).ok();
        match bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
            Some(decoded) => text = decoded,
            None => return Some("a binary body cannot be kept, pick the file again"),
        }
    }
    let params = list_of(data, "params");
    if text.is_empty() && params.is_empty() {
        return None;
    }
    let mut lost = None;
    let body = if kind.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
        BodyDoc {
            kind: BodyKind::Form,
            // Chrome copies the encoded text into `params`, Firefox decodes it first, while `text` is always
            // what was sent.
            form: match text.is_empty() {
                false => foreign::form_pairs(&text),
                true => params
                    .iter()
                    .map(|one| Field::new(field_of(one, "name"), field_of(one, "value")))
                    .collect(),
            },
            ..BodyDoc::default()
        }
    } else if kind.eq_ignore_ascii_case("multipart/form-data") {
        let parts: Vec<PartDoc> = match params {
            [] => multipart(&mime, &text),
            params => params.iter().map(part).collect(),
        };
        if parts.iter().any(|one| one.kind == PartKind::File) {
            lost = Some("attached files are not in the HAR, pick the file again before sending");
        }
        BodyDoc {
            kind: BodyKind::Multipart,
            parts,
            ..BodyDoc::default()
        }
    } else if let Some(body) = graphql(&text) {
        body
    } else {
        BodyDoc {
            kind: foreign::text_kind(kind),
            text,
            ..BodyDoc::default()
        }
    };
    // The multipart boundary changes on every send, and the app sets the header for both form types itself.
    if matches!(body.kind, BodyKind::Form | BodyKind::Multipart) {
        doc.headers
            .retain(|header| !header.name.eq_ignore_ascii_case("content-type"));
    }
    doc.body = body;
    lost
}

fn part(param: &Value) -> PartDoc {
    let file_name = field_of(param, "fileName");
    let is_file = !file_name.is_empty();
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
        content_type: field_of(param, "contentType"),
        file_name,
        ..PartDoc::default()
    }
}

/// The browser only records the raw multipart body, so it has to be split at the boundary.
fn multipart(mime: &str, text: &str) -> Vec<PartDoc> {
    let Some((_, boundary)) = mime.split_once("boundary=") else {
        return vec![];
    };
    let boundary = format!(
        "--{}",
        boundary
            .split(';')
            .next()
            .unwrap_or_default()
            .trim_matches('"')
    );
    text.split(&boundary)
        .filter_map(|block| {
            let block = block
                .strip_prefix("\r\n")
                .or_else(|| block.strip_prefix('\n'))?;
            let (head, value) = block
                .split_once("\r\n\r\n")
                .or_else(|| block.split_once("\n\n"))?;
            let value = value
                .strip_suffix("\r\n")
                .or_else(|| value.strip_suffix('\n'))
                .unwrap_or(value);
            let quoted = |key: &str| {
                let (_, rest) = head.split_once(&format!(" {key}=\""))?;
                Some(rest.split('"').next().unwrap_or_default().to_owned())
            };
            let content_type = head.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-type")
                    .then(|| value.trim().to_owned())
            });
            let file_name = quoted("filename");
            Some(PartDoc {
                name: quoted("name")?,
                kind: match file_name {
                    Some(_) => PartKind::File,
                    None => PartKind::Text,
                },
                value: match file_name {
                    Some(_) => String::new(),
                    None => value.to_owned(),
                },
                file_name: file_name.unwrap_or_default(),
                content_type: content_type.unwrap_or_default(),
                ..PartDoc::default()
            })
        })
        .collect()
}

/// `{"query": "query …", "variables": {…}}` shown as a GraphQL body can be edited part by part.
fn graphql(text: &str) -> Option<BodyDoc> {
    if !text.trim_start().starts_with('{') || !text.contains("\"query\"") {
        return None;
    }
    let value: Value = serde_json::from_str(text).ok()?;
    let query = value.get("query")?.as_str()?;
    let starts = ["query", "mutation", "subscription", "{", "fragment"];
    if !starts.iter().any(|one| query.trim_start().starts_with(one)) {
        return None;
    }
    let variables = value.get("variables").filter(|one| !one.is_null());
    Some(BodyDoc {
        kind: BodyKind::GraphQl,
        query: query.to_owned(),
        variables: variables
            .map(|one| serde_json::to_string_pretty(one).unwrap_or_default())
            .unwrap_or_default(),
        operation_name: field_of(&value, "operationName"),
        ..BodyDoc::default()
    })
}
