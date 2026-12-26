//! Một method của WADL thành một request.

use s1post_exchange::{path, xml::Element};
use s1post_store::{
    BodyDoc, BodyKind, ExampleDoc, ExampleResponse, Field, PartDoc, PartKind, RequestDoc,
    VariableDoc, id_from,
};
use serde_json::{Map, Value, json};

use super::build::{Builder, Path, documentation};
use crate::{
    model::{essence, is_json, is_xml},
    xsd::{Sampler, Shape, owned},
};

pub struct Call<'c, 'a> {
    pub method: &'a Element,
    pub path: &'c Path<'a>,
}

pub fn request<'a>(builder: &Builder<'_, 'a>, call: &Call<'_, 'a>, owner: &str) -> RequestDoc {
    let method = call.method;
    let verb = match method.value("name").trim() {
        "" => "GET".to_owned(),
        verb => verb.to_uppercase(),
    };
    let title = method
        .children_named("doc")
        .filter_map(|doc| doc.attribute("title"))
        .next();
    let path = match call.path.path.as_str() {
        "" => "/",
        path => path,
    };
    let name = match (title, method.attribute("id")) {
        (Some(title), _) => title.to_owned(),
        (None, Some(id)) => id.to_owned(),
        (None, None) => format!("{verb} {path}"),
    };
    let mut doc = RequestDoc {
        name,
        description: documentation(method),
        method: verb,
        url: call.path.url.clone(),
        params: call.path.endpoint_params.clone(),
        auth: call.path.login.clone(),
        ..RequestDoc::default()
    };
    let asked = method.child("request");
    let params = call.path.params.iter().copied();
    let own = asked
        .into_iter()
        .flat_map(|asked| asked.children_named("param"));
    let mut matrix = vec![];
    for param in params.chain(own) {
        add_param(
            builder,
            &mut doc,
            &mut matrix,
            builder.declared.follow(param),
        );
    }
    path::place_params(&mut doc, |one| {
        let mut variables = builder.variables.borrow_mut();
        if variables.iter().all(|known| known.name != one.name) {
            variables.push(VariableDoc::new(
                &one.name,
                one.value.as_deref().unwrap_or_default(),
            ));
        }
        format!("{{{{{}}}}}", one.name)
    });
    for param in matrix {
        path::add_matrix(
            &mut doc.url,
            &param.name,
            param.value.as_deref().unwrap_or(""),
        );
    }
    if let Some(asked) = asked
        && let Some(first) = asked.children_named("representation").next()
    {
        body(builder, &mut doc, builder.declared.follow(first));
    }
    responses(builder, &mut doc, method, owner);
    doc
}

fn add_param(builder: &Builder, doc: &mut RequestDoc, matrix: &mut Vec<Field>, param: &Element) {
    let name = param.value("name");
    if name.is_empty() {
        return;
    }
    let is_required = param.value("required") == "true";
    let written = ["fixed", "default"]
        .iter()
        .find_map(|key| param.attribute(key));
    let options: Vec<&str> = param
        .children_named("option")
        .map(|option| option.value("value"))
        .collect();
    let value = written
        .or_else(|| options.first().copied())
        .map_or_else(|| sample_of(builder, param), str::to_owned);
    let mut description = documentation(param);
    if options.len() > 1 {
        description = format!("{description} Một trong: {}", options.join(", "));
    }
    let field = Field {
        description: description.trim().to_owned(),
        enabled: is_required || written.is_some() || builder.settings.optional,
        ..Field::new(name, value)
    };
    match param.value("style") {
        "template" => {
            doc.path_params.retain(|one| one.name != name);
            doc.path_params.push(Field {
                enabled: true,
                ..field
            });
        }
        "header" => doc.headers.push(field),
        "matrix" => matrix.extend(field.enabled.then_some(field)),
        _ => {
            doc.params.retain(|one| one.name != name);
            doc.params.push(field);
        }
    }
}

fn sample_of(builder: &Builder, param: &Element) -> String {
    let kind = param.value("type");
    if kind.is_empty() {
        return "string".into();
    }
    let (space, name) = owned(param.resolve(kind));
    builder.schemas.named_value(&space, &name)
}

/// XML theo phần tử mà representation nhắc tới, trống khi schema không có phần tử đó.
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
    // Khai không gian tên ở thẻ ngoài cùng.
    let at = text.find(['>', ' '])?;
    Some(format!("{}{declarations}{}", &text[..at], &text[at..]))
}

fn body(builder: &Builder, doc: &mut RequestDoc, representation: &Element) {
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

/// Mỗi response khai trong WADL thành một ví dụ, và kiểu của cái đầu tiên thành header `Accept`.
fn responses(builder: &Builder, doc: &mut RequestDoc, method: &Element, owner: &str) {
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
