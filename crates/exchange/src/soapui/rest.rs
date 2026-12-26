//! Lời gọi REST và HTTP: đường dẫn, tham số khai ở resource và body.

use s1post_store::{BodyDoc, BodyKind, Field, RequestDoc};

use super::{convert::Converter, expand::Scope};
use crate::{legacy::secrets, xml::Element};

/// Tham số khai ở resource và method: tên, kiểu (`QUERY`, `TEMPLATE`…), giá trị mặc định.
pub struct Parameter {
    name: String,
    style: String,
    value: String,
}

impl<'a> Converter<'a> {
    /// `call` là thẻ `<restRequest>` hay `<request>` của một method REST, `path` tính từ endpoint.
    pub fn rest(
        &mut self,
        call: &'a Element,
        interface: Option<&'a Element>,
        method: &str,
        path: &str,
        declared: Vec<Parameter>,
        scope: &Scope,
    ) -> RequestDoc {
        let path = colon_params(path);
        let path = self.expand(&path, scope);
        let base = interface
            .map_or("", |one| one.value("basePath"))
            .trim_matches('/');
        let full = [base, path.trim_matches('/')]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("/");
        let mut doc = self.start(call, interface, scope, &full);
        doc.method = match method {
            "" => "GET".into(),
            method => method.to_uppercase(),
        };
        self.parameters(call, declared, &mut doc, scope);
        let text = self.expand(&call.child_text("request"), scope);
        self.body(call, &mut doc, text.trim());
        secrets::hide_body(&mut self.variables, &mut doc);
        doc
    }

    /// Giá trị của tham số: cái ghi ở lời gọi, không có thì mặc định khai ở resource.
    fn parameters(
        &mut self,
        call: &Element,
        mut declared: Vec<Parameter>,
        doc: &mut RequestDoc,
        scope: &Scope,
    ) {
        for one in call
            .child("parameters")
            .into_iter()
            .flat_map(Element::elements)
        {
            // Request của step HTTP khai cả tên và kiểu; request REST chỉ ghi `key` và `value`.
            let (name, value, style) = match one.name.as_str() {
                "entry" => (
                    one.value("key").to_owned(),
                    one.value("value").to_owned(),
                    None,
                ),
                _ => (
                    one.child_text("name"),
                    one.child_text("value"),
                    Some(one.child_text("style")),
                ),
            };
            match declared.iter_mut().find(|known| known.name == name) {
                Some(known) => known.value = value,
                None => declared.push(Parameter {
                    name,
                    style: style.unwrap_or_else(|| "QUERY".into()),
                    value,
                }),
            }
        }
        for one in declared {
            if one.name.is_empty() {
                continue;
            }
            let value = self.expand(&one.value, scope);
            let value = self.variables.hide(&one.name, &value);
            let field = Field::new(&one.name, value);
            match one.style.as_str() {
                "TEMPLATE" => doc.path_params.push(field),
                "HEADER" => doc.headers.push(field),
                "QUERY" => doc.params.push(Field {
                    enabled: field.value.as_deref() != Some(""),
                    ..field
                }),
                _ => {}
            }
        }
        for segment in doc.url.split('/') {
            if let Some(name) = segment.strip_prefix(':')
                && doc.path_params.iter().all(|one| one.name != name)
            {
                doc.path_params.push(Field::new(name, ""));
            }
        }
    }

    fn body(&mut self, call: &Element, doc: &mut RequestDoc, text: &str) {
        if ["GET", "HEAD", "DELETE", "OPTIONS"].contains(&doc.method.as_str()) && text.is_empty() {
            return;
        }
        let media = call.value("mediaType");
        if media.starts_with("application/x-www-form-urlencoded") && text.is_empty() {
            if call.value("postQueryString") == "true" {
                doc.body = BodyDoc {
                    kind: BodyKind::Form,
                    form: std::mem::take(&mut doc.params),
                    ..BodyDoc::default()
                };
            }
            return;
        }
        if text.is_empty() {
            return;
        }
        let kind = match () {
            _ if media.contains("json") => BodyKind::Json,
            _ if media.contains("xml") => BodyKind::Xml,
            _ if text.starts_with(['{', '[']) => BodyKind::Json,
            _ if text.starts_with('<') => BodyKind::Xml,
            _ => BodyKind::Text,
        };
        let own = match kind {
            BodyKind::Json => "application/json",
            BodyKind::Xml => "application/xml",
            _ => "text/plain",
        };
        let is_named = doc
            .headers
            .iter()
            .any(|one| one.name.eq_ignore_ascii_case("content-type"));
        if !media.is_empty() && media != own && !is_named {
            doc.headers.push(Field::new("Content-Type", media));
        }
        doc.body = BodyDoc {
            kind,
            text: text.replace("\r\n", "\n").replace('\r', "\n"),
            ..BodyDoc::default()
        };
    }
}

/// Resource ở đường dẫn `wanted` cùng method tên `method`: thẻ `<method>` và tham số khai tới đó.
pub fn find_method<'a>(
    interface: &'a Element,
    wanted: &str,
    method: &str,
) -> Option<(&'a Element, Vec<Parameter>)> {
    fn search<'a>(
        at: &'a Element,
        parent: &str,
        outer: &[&'a Element],
        wanted: &str,
        method: &str,
    ) -> Option<(&'a Element, Vec<Parameter>)> {
        for resource in at.children_named("resource") {
            let path = join(parent, resource.value("path"));
            let mut chain = outer.to_vec();
            chain.push(resource);
            if path == wanted.trim_matches('/')
                && let Some(found) = resource
                    .children_named("method")
                    .find(|one| one.value("name") == method)
            {
                chain.push(found);
                return Some((found, parameters(&chain)));
            }
            if let Some(found) = search(resource, &path, &chain, wanted, method) {
                return Some(found);
            }
        }
        None
    }
    search(interface, "", &[], wanted, method)
}

pub fn join(parent: &str, path: &str) -> String {
    let path = path.trim_matches('/');
    match (parent, path) {
        ("", path) => path.to_owned(),
        (parent, "") => parent.to_owned(),
        (parent, path) => format!("{parent}/{path}"),
    }
}

/// Tham số khai trên đường đi từ resource ngoài cùng tới method, cái gần method hơn thắng.
pub fn parameters(chain: &[&Element]) -> Vec<Parameter> {
    let mut found: Vec<Parameter> = vec![];
    let declared = chain
        .iter()
        .filter_map(|one| one.child("parameters"))
        .flat_map(|list| list.children_named("parameter"));
    for one in declared {
        let name = one.child_text("name");
        let value = [one.child_text("value"), one.child_text("default")]
            .into_iter()
            .find(|value| !value.is_empty())
            .unwrap_or_default();
        found.retain(|known| known.name != name);
        found.push(Parameter {
            name,
            style: one.child_text("style"),
            value,
        });
    }
    found
}

/// `{id}` trong đường dẫn thành `:id`, còn `${…}` là property thì để nguyên.
fn colon_params(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(open) = rest.find('{') {
        let Some(length) = rest[open..].find('}') else {
            break;
        };
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        let name = &after[1..length];
        if before.ends_with('$') || name.starts_with('{') {
            out.push_str(&after[..=length]);
        } else {
            out.push(':');
            out.push_str(name);
        }
        rest = &after[length + 1..];
    }
    out + rest
}
