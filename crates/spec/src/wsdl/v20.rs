//! WSDL 2.0.

use std::collections::HashMap;

use s1post_exchange::xml::Element;

use super::{
    model::{Api, Fault, Message, Operation, Part, PartContent, Port, Soap},
    policy::Policies,
    v11::documentation,
};
use crate::xsd::{Name, Sources, WSDL_20, owned};

const SOAP: &str = "http://www.w3.org/ns/wsdl/soap";

#[derive(Default)]
struct Declared<'a> {
    interfaces: HashMap<Name, &'a Element>,
    bindings: HashMap<Name, &'a Element>,
    services: Vec<&'a Element>,
}

pub fn read(sources: &Sources) -> Api {
    let policy = Policies::read(sources).whole();
    let mut all = Declared::default();
    for file in &sources.files {
        let root = &file.document.root;
        if &*root.namespace != WSDL_20 {
            continue;
        }
        let space = root.value("targetNamespace");
        for element in root.elements() {
            let name = (space.to_owned(), element.value("name").to_owned());
            match element.name.as_str() {
                "interface" => _ = all.interfaces.insert(name, element),
                "binding" => _ = all.bindings.insert(name, element),
                "service" => all.services.push(element),
                _ => {}
            }
        }
    }
    let root = &sources.files[0].document.root;
    let mut api = Api {
        documentation: documentation(root),
        ..Api::default()
    };
    for service in &all.services {
        for endpoint in service.children_named("endpoint") {
            let name = endpoint.value("name");
            let binding = owned(endpoint.resolve(endpoint.value("binding")));
            let Some(binding) = all.bindings.get(&binding) else {
                api.notes.push(format!(
                    "Endpoint {name} points to a binding that is not in the WSDL"
                ));
                continue;
            };
            if binding.value("type") != SOAP {
                api.notes.push(format!(
                    "Endpoint {name} does not use SOAP, so the app skipped it"
                ));
                continue;
            }
            let interface = owned(service.resolve(service.value("interface")));
            let version = binding.attribute_in(SOAP, "version");
            api.ports.push(Port {
                service: service.value("name").to_owned(),
                name: name.to_owned(),
                policy,
                soap: if version == Some("1.1") {
                    Soap::V11
                } else {
                    Soap::V12
                },
                address: endpoint.value("address").to_owned(),
                documentation: documentation(endpoint),
                operations: operations(&all, &interface, binding, 0),
                interface,
            });
        }
    }
    api
}

fn operations(all: &Declared, interface: &Name, binding: &Element, depth: usize) -> Vec<Operation> {
    let Some(found) = all.interfaces.get(interface).filter(|_| depth < 8) else {
        return vec![];
    };
    let mut listed: Vec<Operation> = found
        .value("extends")
        .split_whitespace()
        .flat_map(|parent| operations(all, &owned(found.resolve(parent)), binding, depth + 1))
        .collect();
    let faults: HashMap<&str, &Element> = found
        .children_named("fault")
        .map(|fault| (fault.value("name"), fault))
        .collect();
    for operation in found.children_named("operation") {
        let name = operation.value("name");
        let bound = binding
            .children_named("operation")
            .find(|one| one.resolve(one.value("ref")).1 == name);
        let message = |side: &str| {
            let side = operation.child(side)?;
            let element = side.value("element");
            let body = if element.starts_with('#') || element.is_empty() {
                vec![]
            } else {
                vec![Part {
                    name: "body".into(),
                    content: PartContent::Element(owned(side.resolve(element))),
                }]
            };
            Some(Message {
                body,
                ..Message::default()
            })
        };
        let outfaults = operation.children_named("outfault").filter_map(|out| {
            let reference = out.resolve(out.value("ref")).1;
            let fault = faults.get(reference.as_str())?;
            let element = fault.value("element");
            let parts = if element.starts_with('#') || element.is_empty() {
                vec![]
            } else {
                vec![Part {
                    name: reference.clone(),
                    content: PartContent::Element(owned(fault.resolve(element))),
                }]
            };
            Some(Fault {
                name: reference,
                parts,
            })
        });
        listed.push(Operation {
            name: name.to_owned(),
            documentation: documentation(operation),
            action: bound
                .and_then(|one| one.attribute_in(SOAP, "action"))
                .unwrap_or_default()
                .to_owned(),
            addressing_action: super::v11::addressing_action(operation),
            rpc: false,
            encoded: false,
            input: message("input").unwrap_or_default(),
            output: message("output"),
            faults: outfaults.collect(),
        });
    }
    listed
}
