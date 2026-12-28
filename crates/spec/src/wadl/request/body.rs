//! Sample bodies and response examples, built from representations.

use s1post_exchange::xml::Element;
use s1post_store::{
    BodyDoc, BodyKind, ExampleDoc, ExampleResponse, Field, PartDoc, PartKind, RequestDoc, id_from,
};
use serde_json::{Map, Value, json};

use super::sample_of;
use crate::{
    model::{essence, is_json, is_xml},
    wadl::build::{Builder, documentation},
    xsd::{Sampler, Shape, owned},
};

/// XML for the element the representation names, empty when the schema has no such element.
fn xml_sample(builder: &Builder, representation: &Element) -> Option<String> {
    let element = representation.attribute("element")?;
    let name = owned(representation.resolve(element));
    builder.schemas.element(&name)?;
    let mut sampler = Sampler::new(builder.schemas, true);
    for (prefix, namespace) in builder.prefixes {
        sampler.prefixes.prefer(namespace, prefix);
    }
    sampler.shape(&Shape::Element(name));
    let text = sampler.take();
    let declarations = sampler.prefixes.declarations();
    // Declare the namespaces on the outermost tag.
    let at = text.find(['>', ' '])?;
    Some(format!("{}{declarations}{}", &text[..at], &text[at..]))
}

pub(super) fn body(builder: &Builder, doc: &mut RequestDoc, representation: &Element) {
    let media = match representation.value("mediaType") {
        "" => "application/xml",
        media => media,
    };
    let kind = essence(media);
    let fields: Vec<&Element> = representation
        .children_named("param")
        .map(|param| builder.declared.follow(param))
        .collect();
    let field = |param: &&Element| {
        let name = param.value("name");
        let value = param
            .attribute("fixed")
            .or_else(|| param.attribute("default"))
            .map_or_else(|| sample_of(builder, param), str::to_owned);
        Field {
            description: documentation(param),
            enabled: param.value("required") == "true" || builder.settings.optional,
            ..Field::new(name, value)
        }
    };
    let body = if kind == "application/x-www-form-urlencoded" {
        BodyDoc {
            kind: BodyKind::Form,
            form: fields.iter().map(field).collect(),
            ..BodyDoc::default()
        }
    } else if kind.starts_with("multipart/") {
        BodyDoc {
            kind: BodyKind::Multipart,
            parts: fields
                .iter()
                .map(|param| {
                    let made = field(param);
                    let is_file = param.value("type").ends_with("base64Binary");
                    PartDoc {
                        name: made.name,
                        value: if is_file {
                            String::new()
                        } else {
                            made.value.unwrap_or_default()
                        },
                        kind: if is_file {
                            PartKind::File
                        } else {
                            PartKind::Text
                        },
                        description: made.description,
                        enabled: made.enabled,
                        ..PartDoc::default()
                    }
                })
                .collect(),
            ..BodyDoc::default()
        }
    } else {
        let (body_kind, text) = if is_xml(&kind) {
            (
                BodyKind::Xml,
                xml_sample(builder, representation).unwrap_or_default(),
            )
        } else if is_json(&kind) {
            let object: Map<String, Value> = fields
                .iter()
                .map(|param| {
                    let sample = field(param).value.unwrap_or_default();
                    (param.value("name").to_owned(), json!(sample))
                })
                .collect();
            let text = serde_json::to_string_pretty(&object).unwrap_or_default();
            (BodyKind::Json, text)
        } else {
            (BodyKind::Text, String::new())
        };
        BodyDoc {
            kind: body_kind,
            text,
            ..BodyDoc::default()
        }
    };
    let own = match body.kind {
        BodyKind::Json => "application/json",
        BodyKind::Xml => "application/xml",
        BodyKind::Text => "text/plain",
        _ => "",
    };
    if !own.is_empty() && own != media && doc.headers.iter().all(|one| !is_content_type(one)) {
        doc.headers.push(Field::new("Content-Type", media));
    }
    doc.body = body;
}

fn is_content_type(field: &Field) -> bool {
    field.name.eq_ignore_ascii_case("content-type")
}

/// Each response declared in WADL becomes an example, and the first one's type the `Accept` header.
pub(super) fn responses(builder: &Builder, doc: &mut RequestDoc, method: &Element, owner: &str) {
    let mut accept = None;
    for response in method.children_named("response") {
        let status: u16 = response
            .value("status")
            .split_whitespace()
            .next()
            .and_then(|code| code.parse().ok())
            .unwrap_or(200);
        let Some(representation) = response.children_named("representation").next() else {
            continue;
        };
        let representation = builder.declared.follow(representation);
        let media = representation.value("mediaType");
        if accept.is_none() && status < 300 && !media.is_empty() {
            accept = Some(media.to_owned());
        }
        if !builder.settings.examples {
            continue;
        }
        let body = xml_sample(builder, representation).unwrap_or_default();
        if body.is_empty() && media.is_empty() {
            continue;
        }
        let name = format!("Response {status}");
        doc.examples.push(ExampleDoc {
            id: id_from(&format!("{owner} {} {name}", doc.name)),
            name,
            response: ExampleResponse {
                status,
                headers: match media {
                    "" => vec![],
                    media => vec![Field::new("Content-Type", media)],
                },
                body,
                ..ExampleResponse::default()
            },
            ..ExampleDoc::default()
        });
    }
    if let Some(accept) = accept
        && doc
            .headers
            .iter()
            .all(|one| !one.name.eq_ignore_ascii_case("accept"))
    {
        doc.headers.insert(0, Field::new("Accept", accept));
    }
}
