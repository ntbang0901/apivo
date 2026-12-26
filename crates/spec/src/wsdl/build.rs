//! Dựng collection từ dịch vụ đã đọc: mỗi port một folder, mỗi operation một request.

use std::{collections::HashMap, sync::Arc};

use s1post_exchange::{Bundle, xml::Element};
use s1post_store::{
    BodyDoc, BodyKind, CollectionDoc, Doc, ExampleDoc, ExampleResponse, Field, FolderDoc,
    RequestDoc, Tree, VariableDoc, id_from,
};
use url::Url;

use super::{
    envelope::Envelopes,
    model::{Api, Operation, Port, Soap},
};
use crate::xsd::Schemas;

#[derive(Clone, Copy)]
pub struct Settings {
    pub soap: Soap,
    pub fill_optional: bool,
    pub examples: bool,
}

pub struct Input<'s, 'a> {
    pub api: &'s Api,
    pub schemas: &'s Schemas<'a>,
    /// Tiền tố mà WSDL và schema đang dùng, để phong bì đọc quen mắt.
    pub prefixes: &'s [(String, String)],
    /// Địa chỉ WSDL được tải về, để hiểu địa chỉ dịch vụ tương đối.
    pub from: Option<&'s str>,
    pub name: String,
}

pub fn build(input: &Input, settings: Settings) -> Bundle {
    let api = input.api;
    let mut bundle = Bundle::default();
    for note in &api.notes {
        bundle.note("", note.clone());
    }
    let ports = chosen(&api.ports, settings.soap, &mut bundle);
    let id = id_from(&format!("wsdl {}", input.name));
    let mut addresses = Addresses::default();
    let services = ports
        .iter()
        .map(|port| &port.service)
        .collect::<std::collections::HashSet<_>>();
    let folders = ports
        .iter()
        .map(|port| {
            let name = match (services.len() > 1, port.service.as_str()) {
                (true, service) if !service.is_empty() => format!("{service} / {}", port.name),
                _ => port.name.clone(),
            };
            let folder = id_from(&format!("{id} {} {}", port.service, port.name));
            let url = addresses.of(&port.address, input.from, &mut bundle, &name);
            let envelopes = Envelopes {
                schemas: input.schemas,
                prefixes: input.prefixes,
                fill_optional: settings.fill_optional,
                soap: port.soap,
            };
            let mut taken: HashMap<&str, usize> = HashMap::new();
            let children = port
                .operations
                .iter()
                .map(|operation| {
                    let count = taken.entry(&operation.name).or_default();
                    *count += 1;
                    let label = match *count {
                        1 => operation.name.clone(),
                        count => format!("{} {count}", operation.name),
                    };
                    let request_id = id_from(&format!("{folder} {label}"));
                    let doc = request(operation, label, &url, &envelopes, settings, &request_id);
                    Tree {
                        id: request_id,
                        doc: Arc::new(Doc::Request(Box::new(doc))),
                        children: vec![],
                    }
                })
                .collect();
            let about = format!("SOAP {}", port.soap.label());
            Tree {
                id: folder,
                doc: Arc::new(Doc::Folder(FolderDoc {
                    name,
                    description: paragraphs(&port.documentation, &about),
                    ..FolderDoc::default()
                })),
                children,
            }
        })
        .collect();
    bundle.collections.push(Tree {
        id,
        doc: Arc::new(Doc::Collection(CollectionDoc {
            name: input.name.clone(),
            description: api.documentation.clone(),
            variables: addresses.variables,
            ..CollectionDoc::default()
        })),
        children: folders,
    });
    bundle
}

/// Dịch vụ nói cả hai đời SOAP thì chỉ lấy đời người dùng chọn.
fn chosen<'p>(ports: &'p [Port], wanted: Soap, bundle: &mut Bundle) -> Vec<&'p Port> {
    let both = |port: &Port| {
        ports
            .iter()
            .any(|other| other.interface == port.interface && other.soap != port.soap)
    };
    if ports.iter().any(both) {
        let other = if wanted == Soap::V11 { "1.2" } else { "1.1" };
        bundle.note(
            "",
            format!(
                "Dịch vụ nói cả SOAP 1.1 và 1.2; đã lấy {}. Muốn lấy {other} thì đổi lựa chọn đời SOAP",
                wanted.label()
            ),
        );
    }
    ports
        .iter()
        .filter(|port| port.soap == wanted || !both(port))
        .collect()
}

/// Máy chủ của các port thành biến: đổi môi trường thì chỉ đổi biến.
#[derive(Default)]
struct Addresses {
    variables: Vec<VariableDoc>,
    known: Vec<(String, String)>,
}

/// Địa chỉ của một port đã tách thành phần URL và các tham số sau dấu `?`.
struct Endpoint {
    url: String,
    params: Vec<Field>,
}

impl Addresses {
    fn variable(&mut self, value: &str) -> String {
        if let Some((_, name)) = self.known.iter().find(|(known, _)| known == value) {
            return name.clone();
        }
        let name = match self.known.len() {
            0 => "baseUrl".to_owned(),
            count => format!("baseUrl{}", count + 1),
        };
        self.variables.push(VariableDoc::new(&name, value));
        self.known.push((value.to_owned(), name.clone()));
        name
    }

    fn of(
        &mut self,
        address: &str,
        from: Option<&str>,
        bundle: &mut Bundle,
        port: &str,
    ) -> Endpoint {
        let base = from.and_then(|from| Url::parse(from).ok());
        let parsed = match Url::parse(address) {
            Ok(url) => Some(url),
            Err(_) => base.as_ref().and_then(|base| base.join(address).ok()),
        };
        let parsed =
            parsed.filter(|url| matches!(url.scheme(), "http" | "https") && !address.is_empty());
        let Some(url) = parsed else {
            let name = self.variable(address);
            return Endpoint {
                url: format!("{{{{{name}}}}}"),
                params: vec![],
            };
        };
        let origin = url.origin().ascii_serialization();
        if let Some(base) = &base
            && base.origin() != url.origin()
        {
            bundle.note(
                port,
                format!(
                    "WSDL ghi địa chỉ dịch vụ là {origin}, khác máy chủ đã tải WSDL. Gửi không được thì \
                     đổi biến của địa chỉ này"
                ),
            );
        }
        let name = self.variable(&origin);
        let params = url
            .query()
            .into_iter()
            .flat_map(|query| query.split('&'))
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) => Field::new(key, value),
                None => Field {
                    name: pair.to_owned(),
                    ..Field::default()
                },
            })
            .collect();
        Endpoint {
            url: format!("{{{{{name}}}}}{}", url.path().trim_end_matches('/')),
            params,
        }
    }
}

fn request(
    operation: &Operation,
    name: String,
    endpoint: &Endpoint,
    envelopes: &Envelopes,
    settings: Settings,
    id: &str,
) -> RequestDoc {
    let action = &operation.action;
    let headers = match envelopes.soap {
        Soap::V11 => vec![
            Field::new("Content-Type", "text/xml; charset=utf-8"),
            Field::new("SOAPAction", format!("\"{action}\"")),
        ],
        Soap::V12 => {
            let mut media = "application/soap+xml; charset=utf-8".to_owned();
            if !action.is_empty() {
                media += &format!("; action=\"{action}\"");
            }
            vec![Field::new("Content-Type", media)]
        }
    };
    let response_type = match envelopes.soap {
        Soap::V11 => "text/xml; charset=utf-8",
        Soap::V12 => "application/soap+xml; charset=utf-8",
    };
    let example = |name: String, status: u16, reason: &str, body: String| ExampleDoc {
        id: id_from(&format!("{id} {name}")),
        name,
        response: ExampleResponse {
            status,
            reason: reason.into(),
            headers: vec![Field::new("Content-Type", response_type)],
            body,
            language: "xml".into(),
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    };
    let mut examples = vec![];
    if settings.examples {
        if let Some(output) = &operation.output {
            let body = envelopes.response(operation, output);
            examples.push(example("Response mẫu".into(), 200, "OK", body));
        }
        for fault in &operation.faults {
            let body = envelopes.fault(operation, fault);
            let name = format!("Fault {}", fault.name);
            examples.push(example(name, 500, "Internal Server Error", body));
        }
    }
    RequestDoc {
        name,
        description: operation.documentation.clone(),
        method: "POST".into(),
        url: endpoint.url.clone(),
        params: endpoint.params.clone(),
        headers,
        body: BodyDoc {
            kind: BodyKind::Xml,
            text: envelopes.request(operation),
            ..BodyDoc::default()
        },
        examples,
        ..RequestDoc::default()
    }
}

fn paragraphs(first: &str, second: &str) -> String {
    [first, second]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Mọi tiền tố khai ở bất cứ đâu trong các file.
pub fn declared_prefixes(root: &Element, into: &mut Vec<(String, String)>) {
    let mut all = vec![root];
    all.extend(root.descendants());
    for element in all {
        for (prefix, namespace) in element.namespaces() {
            into.push((prefix.to_owned(), namespace.to_owned()));
        }
    }
}
