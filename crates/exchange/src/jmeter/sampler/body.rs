//! Parameters and files of an HTTP Request into a body.

use s1post_store::{BodyDoc, BodyKind, Field, PartDoc, PartKind, RequestDoc};

use super::Argument;
use crate::{
    jmeter::{
        convert::Converter,
        functions::expand,
        plan::{flag, items, prop},
    },
    xml::Element,
};

impl Converter<'_> {
    pub(super) fn body(
        &mut self,
        element: &Element,
        doc: &mut RequestDoc,
        arguments: Vec<Argument>,
    ) {
        let is_raw = flag(element, "HTTPSampler.postBodyRaw");
        let files = items(element, "HTTPsampler.Files", "HTTPFileArgs.files");
        let has_body = !["GET", "HEAD", "DELETE", "OPTIONS"].contains(&doc.method.as_str());
        if is_raw {
            let text: String = arguments.into_iter().map(|one| one.value).collect();
            if !text.is_empty() {
                doc.body = raw_body(text, &doc.headers);
            }
            return;
        }
        let fields: Vec<Field> = arguments
            .into_iter()
            .map(|one| Field {
                value: (one.use_equals || !one.value.is_empty()).then_some(one.value),
                name: one.name,
                ..Field::default()
            })
            .collect();
        if !has_body {
            doc.params.extend(fields);
            return;
        }
        let files: Vec<(String, String, String)> = files
            .into_iter()
            .map(|one| {
                (
                    expand(&prop(one, "File.paramname"), &mut self.found),
                    expand(&prop(one, "File.path"), &mut self.found),
                    prop(one, "File.mimetype"),
                )
            })
            .filter(|(_, path, _)| !path.is_empty())
            .collect();
        if let [(name, path, _)] = &files[..]
            && name.is_empty()
            && fields.is_empty()
        {
            doc.body = BodyDoc {
                kind: BodyKind::File,
                file: path.clone(),
                ..BodyDoc::default()
            };
        } else if flag(element, "HTTPSampler.DO_MULTIPART_POST") || !files.is_empty() {
            let text = fields.into_iter().map(|field| PartDoc {
                name: field.name,
                value: field.value.unwrap_or_default(),
                ..PartDoc::default()
            });
            let files = files.into_iter().map(|(name, path, media)| PartDoc {
                name,
                kind: PartKind::File,
                files: vec![path],
                content_type: media,
                ..PartDoc::default()
            });
            doc.body = BodyDoc {
                kind: BodyKind::Multipart,
                parts: text.chain(files).collect(),
                ..BodyDoc::default()
            };
        } else if !fields.is_empty() {
            doc.body = BodyDoc {
                kind: BodyKind::Form,
                form: fields,
                ..BodyDoc::default()
            };
        }
    }
}

/// Type of a ready-written body from the `Content-Type` header, else guessed from the first characters.
fn raw_body(text: String, headers: &[Field]) -> BodyDoc {
    let declared = headers
        .iter()
        .find(|one| one.name.eq_ignore_ascii_case("content-type"))
        .and_then(|one| one.value.as_deref())
        .unwrap_or_default();
    let start = text.trim_start();
    let kind = if declared.contains("json") || declared.is_empty() && start.starts_with(['{', '['])
    {
        BodyKind::Json
    } else if declared.contains("xml") || declared.is_empty() && start.starts_with('<') {
        BodyKind::Xml
    } else {
        BodyKind::Text
    };
    BodyDoc {
        kind,
        text: text.replace("\r\n", "\n").replace('\r', "\n"),
        ..BodyDoc::default()
    }
}
