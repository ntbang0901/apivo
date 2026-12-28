//! Build a collection from the service read: a folder per port, a request per operation.

use std::{collections::HashMap, sync::Arc};

use super::{
    envelope::Envelopes,
    model::{Api, Operation, Port, Soap},
    policy::Policy,
};
use crate::xsd::Schemas;
use s1post_exchange::{
    Addresses, Beside, Bundle, Endpoint, Variables, add_review_notes, avoid_environments,
    soap::script_variables,
};
use s1post_store::{
    BodyDoc, BodyKind, CollectionDoc, Doc, ExampleDoc, ExampleResponse, Field, FolderDoc,
    RequestDoc, Tree, VariableDoc, id_from,
};

#[derive(Clone, Copy)]
pub struct Settings {
    pub soap: Soap,
    pub fill_optional: bool,
    pub examples: bool,
}

pub struct Input<'s, 'a> {
    pub api: &'s Api,
    pub schemas: &'s Schemas<'a>,
    /// Prefixes used by the WSDL and schemas, so the envelope reads familiarly.
    pub prefixes: &'s [(String, String)],
    pub beside: &'s dyn Beside,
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
    let mut hidden = Variables::default();
    // The service address may be relative to where the WSDL was downloaded from.
    let from = input.beside.address();
    let services = ports
        .iter()
        .map(|port| &port.service)
        .collect::<std::collections::HashSet<_>>();
    let policies: Vec<Policy> = ports.iter().map(|port| port.policy).collect();
    let mut placeholders: Vec<VariableDoc> = vec![];
    let folders = ports
        .iter()
        .map(|port| {
            let name = match (services.len() > 1, port.service.as_str()) {
                (true, service) if !service.is_empty() => format!("{service} / {}", port.name),
                _ => port.name.clone(),
            };
            let folder = id_from(&format!("{id} {} {}", port.service, port.name));
            let url = addresses.without_secrets(&port.address, from, &mut hidden);
            note_other_server(&mut bundle, &name, &url, from);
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
                    let mut doc =
                        request(operation, label, &url, &envelopes, settings, &request_id);
                    let (first, script) = port.policy.header(operation, &port.interface, &url.url);
                    for one in script_variables(&first) {
                        if placeholders.iter().all(|known| known.name != one.name) {
                            placeholders.push(one);
                        }
                    }
                    doc.body.text = envelopes.request(operation, &first);
                    doc.scripts.before_request = script;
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
    let mut variables = [addresses.variables, hidden.list.clone()].concat();
    for one in Policy::variables(&policies).into_iter().chain(placeholders) {
        if variables.iter().all(|known| known.name != one.name) {
            variables.push(one);
        }
    }
    bundle.collections.push(Tree {
        id,
        doc: Arc::new(Doc::Collection(CollectionDoc {
            name: input.name.clone(),
            description: api.documentation.clone(),
            variables,
            ..CollectionDoc::default()
        })),
        children: folders,
    });
    avoid_environments(&mut bundle, &mut hidden, input.beside);
    Policy::notes(&policies, &mut bundle);
    if !hidden.secrets.is_empty() {
        add_review_notes(&mut bundle, &hidden);
    }
    bundle
}

/// A WSDL is often copied from an internal server while still naming the old address.
fn note_other_server(bundle: &mut Bundle, place: &str, endpoint: &Endpoint, from: Option<&str>) {
    let (Some(origin), Some(from)) = (&endpoint.origin, from) else {
        return;
    };
    if !from.starts_with(origin.as_str()) {
        bundle.note(
            place,
            format!(
                "The WSDL gives the service address as {origin}, not the server it was downloaded from. If sending fails, \
                change the variable for this address"
            ),
        );
    }
}

/// A service declaring both SOAP versions only gets the one the user chose.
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
                "The service declares both SOAP 1.1 and 1.2; imported {}. To import {other}, choose it under \"SOAP version\" before importing",
                wanted.label()
            ),
        );
    }
    ports
        .iter()
        .filter(|port| port.soap == wanted || !both(port))
        .collect()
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
            examples.push(example("Sample response".into(), 200, "OK", body));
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
        auth: endpoint.login.clone(),
        headers,
        body: BodyDoc {
            kind: BodyKind::Xml,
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
