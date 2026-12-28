use s1post_core::value_to_text;
use s1post_model::{BodyDef, BodyMode, FileSource, FormContent, FormPart, GraphQl};
use serde_json::Value;

use super::fields::{describe, description, field, param};
use crate::{BodyDoc, BodyKind, PartDoc, PartKind};

/// `None` when the request has no body.
pub(super) fn to_model(doc: &BodyDoc) -> Option<BodyDef> {
    let (mode, language) = match doc.kind {
        BodyKind::None => return None,
        BodyKind::Json => (BodyMode::Raw, Some("json")),
        BodyKind::Xml => (BodyMode::Raw, Some("xml")),
        BodyKind::Html => (BodyMode::Raw, Some("html")),
        BodyKind::JavaScript => (BodyMode::Raw, Some("javascript")),
        BodyKind::Text => (BodyMode::Raw, Some("text")),
        BodyKind::Form => (BodyMode::UrlEncoded, None),
        BodyKind::Multipart => (BodyMode::FormData, None),
        BodyKind::File => (BodyMode::File, None),
        BodyKind::GraphQl => (BodyMode::GraphQl, None),
    };
    let is = |wanted: &BodyMode| mode == *wanted;
    Some(BodyDef {
        raw: (is(&BodyMode::Raw) || !doc.text.is_empty()).then(|| doc.text.clone()),
        language: language.map(str::to_owned),
        urlencoded: doc.form.iter().map(param).collect(),
        formdata: doc.parts.iter().map(part_to_model).collect(),
        file: (is(&BodyMode::File) && !doc.file.is_empty())
            .then(|| FileSource::Path(doc.file.clone())),
        graphql: is(&BodyMode::GraphQl).then(|| GraphQl {
            query: doc.query.clone(),
            variables: describe(&doc.variables),
            operation_name: Some(doc.operation_name.clone()).filter(|name| !name.is_empty()),
        }),
        mode: Some(mode),
        ..BodyDef::default()
    })
}

pub(super) fn from_model(body: Option<&BodyDef>) -> BodyDoc {
    let Some(body) = body else {
        return BodyDoc::default();
    };
    let kind = match (&body.mode, body.language.as_deref()) {
        _ if body.disabled => BodyKind::None,
        (Some(BodyMode::Raw), Some("json")) => BodyKind::Json,
        (Some(BodyMode::Raw), Some("xml")) => BodyKind::Xml,
        (Some(BodyMode::Raw), Some("html")) => BodyKind::Html,
        (Some(BodyMode::Raw), Some("javascript")) => BodyKind::JavaScript,
        (Some(BodyMode::Raw), _) => BodyKind::Text,
        (Some(BodyMode::UrlEncoded), _) => BodyKind::Form,
        (Some(BodyMode::FormData), _) => BodyKind::Multipart,
        (Some(BodyMode::File), _) => BodyKind::File,
        (Some(BodyMode::GraphQl), _) => BodyKind::GraphQl,
        (Some(BodyMode::Other(_)) | None, _) => BodyKind::None,
    };
    let mut doc = BodyDoc {
        kind,
        text: body.raw.clone().unwrap_or_default(),
        form: body.urlencoded.iter().map(field).collect(),
        parts: body.formdata.iter().map(part_from_model).collect(),
        ..BodyDoc::default()
    };
    match &body.file {
        Some(FileSource::Path(path)) => doc.file = path.clone(),
        // Content written directly in the collection: sent as plain text, with no file needed on
        // this machine.
        Some(FileSource::Content(text)) if kind == BodyKind::File => {
            doc.kind = BodyKind::Text;
            doc.text = text.clone();
        }
        _ => {}
    }
    if let Some(graphql) = &body.graphql {
        doc.query = graphql.query.clone();
        doc.variables = match &graphql.variables {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => text.clone(),
            Some(value) => {
                serde_json::to_string_pretty(value).unwrap_or_else(|_| value_to_text(value))
            }
        };
        doc.operation_name = graphql.operation_name.clone().unwrap_or_default();
    }
    doc
}

fn part_to_model(part: &PartDoc) -> FormPart {
    let text = |text: &String| Some(text.clone()).filter(|text| !text.is_empty());
    FormPart {
        key: part.name.clone(),
        content: match part.kind {
            PartKind::Text => FormContent::Text(part.value.clone()),
            PartKind::File if part.files.is_empty() && !part.content.is_empty() => {
                FormContent::Inline(part.content.clone())
            }
            PartKind::File => FormContent::Files(part.files.clone()),
        },
        content_type: text(&part.content_type),
        file_name: text(&part.file_name),
        disabled: !part.enabled,
        extra: describe(&part.description)
            .map(|value| ("description".to_owned(), value))
            .into_iter()
            .collect(),
    }
}

fn part_from_model(part: &FormPart) -> PartDoc {
    let blank = PartDoc::default();
    let content = match &part.content {
        FormContent::Text(text) => PartDoc {
            value: text.clone(),
            ..blank
        },
        FormContent::Files(files) => PartDoc {
            kind: PartKind::File,
            files: files.clone(),
            ..blank
        },
        FormContent::Inline(text) => PartDoc {
            kind: PartKind::File,
            content: text.clone(),
            ..blank
        },
    };
    PartDoc {
        name: part.key.clone(),
        content_type: part.content_type.clone().unwrap_or_default(),
        file_name: part.file_name.clone().unwrap_or_default(),
        description: description(part.extra.get("description")),
        enabled: !part.disabled,
        ..content
    }
}
