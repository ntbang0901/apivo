//! The request body written as text.

use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_model::{BodyDef, BodyMode, FileSource, FormContent};
use s1post_store::{BodyDoc, BodyKind};
use serde_json::Value;

use super::one_line;

const BOUNDARY: &str = "s1post-boundary";
/// Name for a file kept inside the collection that has no name.
pub(super) const UNNAMED: &str = "file";
/// Characters that can be written directly in a form body.
const FORM: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Whether the field at `place` of the body is written: only the selected body and enabled rows are present.
pub(super) fn writes(body: &BodyDoc, place: &str) -> bool {
    let mut parts = place.split('/');
    let part = parts.next().unwrap_or_default();
    let index = parts.next().and_then(|index| index.parse::<usize>().ok());
    match body.kind {
        BodyKind::None | BodyKind::File => false,
        BodyKind::Form => {
            let row = index.and_then(|index| body.form.get(index));
            part == "form" && row.is_none_or(|row| row.enabled)
        }
        BodyKind::Multipart => {
            let row = index.and_then(|index| body.parts.get(index));
            part == "parts" && row.is_none_or(|row| row.enabled)
        }
        BodyKind::GraphQl => part == "query" || part == "variables",
        BodyKind::Json | BodyKind::Xml | BodyKind::Html | BodyKind::JavaScript | BodyKind::Text => {
            part == "text"
        }
    }
}

/// Content of a file kept in the collection as base64, when it is text. A `.http` file cannot hold
/// arbitrary bytes.
pub(super) fn readable(content: &str) -> Option<String> {
    String::from_utf8(STANDARD.decode(content.trim()).ok()?).ok()
}

/// The content type to declare, and the body text. `None` when there is nothing to send.
pub(super) fn body(body: &BodyDef) -> Option<(Option<String>, String)> {
    if body.disabled {
        return None;
    }
    let found = match body.mode.as_ref()? {
        BodyMode::Raw => {
            let kind = match body.language.as_deref() {
                Some("json") => "application/json",
                Some("xml") => "application/xml",
                Some("html") => "text/html",
                Some("javascript") => "application/javascript",
                _ => "text/plain",
            };
            (Some(kind.into()), body.raw.clone()?)
        }
        BodyMode::UrlEncoded => {
            let pairs: Vec<String> = body
                .urlencoded
                .iter()
                .filter(|param| !param.disabled)
                .map(|param| {
                    let value = param.value.as_deref().unwrap_or_default();
                    format!("{}={}", encode(&param.key, FORM), encode(value, FORM))
                })
                .collect();
            (
                Some("application/x-www-form-urlencoded".into()),
                pairs.join("&"),
            )
        }
        BodyMode::FormData => (
            Some(format!("multipart/form-data; boundary={BOUNDARY}")),
            multipart(body),
        ),
        BodyMode::File => match body.file.as_ref()? {
            FileSource::Path(path) => (None, format!("< {path}")),
            FileSource::Content(text) => (None, text.clone()),
        },
        BodyMode::GraphQl => (Some("application/json".into()), graphql(body)?),
        BodyMode::Other(_) => return None,
    };
    Some(found)
}

/// Percent-encode, keeping `{{variables}}` so the reader can still replace them.
pub(super) fn encode(text: &str, set: &'static AsciiSet) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{")
        && let Some((name, after)) = after.split_once("}}")
    {
        out += &utf8_percent_encode(before, set).to_string();
        out += &format!("{{{{{name}}}}}");
        rest = after;
    }
    out + &utf8_percent_encode(rest, set).to_string()
}

fn multipart(body: &BodyDef) -> String {
    let mut lines = vec![];
    for part in body.formdata.iter().filter(|part| !part.disabled) {
        let name = one_line(&part.key);
        let mut add = |file: Option<&str>, content: String| {
            lines.push(format!("--{BOUNDARY}"));
            let file = file.map(|file| format!("; filename=\"{}\"", one_line(file)));
            lines.push(format!(
                "Content-Disposition: form-data; name=\"{name}\"{}",
                file.unwrap_or_default()
            ));
            if let Some(kind) = &part.content_type {
                lines.push(format!("Content-Type: {}", one_line(kind)));
            }
            lines.push(String::new());
            lines.push(content);
        };
        match &part.content {
            FormContent::Text(text) => add(None, text.clone()),
            FormContent::Files(files) => {
                for path in files {
                    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
                    let file = part.file_name.as_deref().unwrap_or(file);
                    add(Some(file), format!("< {path}"));
                }
            }
            FormContent::Inline(content) => {
                let file = part.file_name.as_deref().unwrap_or(UNNAMED);
                add(
                    Some(file),
                    readable(content).unwrap_or_else(|| format!("< ./{}", one_line(file))),
                );
            }
        }
    }
    lines.push(format!("--{BOUNDARY}--"));
    lines.join("\n")
}

/// Send GraphQL as a JSON body, which every reader understands.
fn graphql(body: &BodyDef) -> Option<String> {
    let graphql = body.graphql.as_ref()?;
    let quoted = |text: &str| Value::from(text).to_string();
    let mut fields = vec![format!("  \"query\": {}", quoted(&graphql.query))];
    let variables = match &graphql.variables {
        // Typed text may still hold `{{variables}}` and so may not be JSON yet, concatenate it verbatim.
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(value) => value.to_string(),
    };
    if !variables.is_empty() {
        fields.push(format!("  \"variables\": {variables}"));
    }
    if let Some(name) = &graphql.operation_name {
        fields.push(format!("  \"operationName\": {}", quoted(name)));
    }
    Some(format!("{{\n{}\n}}", fields.join(",\n")))
}
