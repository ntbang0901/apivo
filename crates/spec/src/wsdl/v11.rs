//! WSDL 1.1.

mod operation;

use std::collections::HashMap;

use s1post_exchange::xml::Element;

use super::{
    model::{Api, Operation, Port, Soap},
    policy::Policies,
};
use crate::xsd::{Name, Sources, WSDL_11, lookup, owned};

use operation::operation;

const SOAP_11: &str = "http://schemas.xmlsoap.org/wsdl/soap/";
const SOAP_12: &str = "http://schemas.xmlsoap.org/wsdl/soap12/";

/// Declarations of every file, looked up by full name.
#[derive(Default)]
struct Declared<'a> {
    messages: HashMap<Name, &'a Element>,
    port_types: HashMap<Name, &'a Element>,
    bindings: Vec<(Name, &'a Element)>,
    services: Vec<&'a Element>,
}

fn declared<'a>(sources: &'a Sources) -> Declared<'a> {
    let mut all = Declared::default();
    for file in &sources.files {
        let root = &file.document.root;
        if &*root.namespace != WSDL_11 {
            continue;
        }
        let space = root.value("targetNamespace");
        for element in root.elements() {
            let name = (space.to_owned(), element.value("name").to_owned());
            match element.name.as_str() {
                "message" => _ = all.messages.insert(name, element),
                "portType" => _ = all.port_types.insert(name, element),
                "binding" if &*element.namespace == WSDL_11 => all.bindings.push((name, element)),
                "service" => all.services.push(element),
                _ => {}
            }
        }
    }
    all
}

pub fn read(sources: &Sources) -> Api {
    let all = declared(sources);
    let policies = Policies::read(sources);
    let root = &sources.files[0].document.root;
    let mut api = Api {
        name: root.value("name").to_owned(),
        documentation: documentation(root),
        ..Api::default()
    };
    if all.services.is_empty() {
        abstract_ports(&all, &policies, &mut api);
        return api;
    }
    for service in &all.services {
        if api.documentation.is_empty() {
            api.documentation = documentation(service);
        }
        for port in service.children_named("port") {
            let binding = owned(port.resolve(port.value("binding")));
            let Some((_, binding)) = all.bindings.iter().find(|(name, _)| *name == binding) else {
                api.notes.push(format!(
                    "Port {} points to a binding that is not in the WSDL, so it was skipped",
                    port.value("name")
                ));
                continue;
            };
            let address = port
                .elements()
                .find(|one| one.name == "address")
                .map_or("", |one| one.value("location"));
            match read_binding(&all, binding, &mut api.notes) {
                Some((interface, soap, operations)) => {
                    let mut scopes = vec![port, binding, service];
                    scopes.extend(lookup(&all.port_types, &interface));
                    api.ports.push(Port {
                        service: service.value("name").to_owned(),
                        name: port.value("name").to_owned(),
                        policy: policies.of(&scopes),
                        interface,
                        soap,
                        address: address.to_owned(),
                        documentation: documentation(port),
                        operations,
                    });
                }
                None => api.notes.push(format!(
                    "Port {} does not use SOAP, so the app skipped it",
                    port.value("name")
                )),
            }
        }
    }
    api
}

/// A WSDL describing only the interface has no address: still build the requests and let the user fill it in.
fn abstract_ports<'a>(all: &Declared<'a>, policies: &Policies<'a>, api: &mut Api) {
    for ((_, name), binding) in &all.bindings {
        if let Some((interface, soap, operations)) = read_binding(all, binding, &mut api.notes) {
            let mut scopes = vec![*binding];
            scopes.extend(lookup(&all.port_types, &interface));
            api.ports.push(Port {
                service: String::new(),
                name: name.clone(),
                policy: policies.of(&scopes),
                interface,
                soap,
                address: String::new(),
                documentation: String::new(),
                operations,
            });
        }
    }
    if !api.ports.is_empty() {
        api.notes
            .push("The WSDL declares no service address. Put it in the baseUrl variable".into());
    }
}

/// `None` when the binding does not use SOAP.
fn read_binding(
    all: &Declared,
    binding: &Element,
    notes: &mut Vec<String>,
) -> Option<(Name, Soap, Vec<Operation>)> {
    let soap_binding = binding
        .elements()
        .find(|one| one.name == "binding" && [SOAP_11, SOAP_12].contains(&&*one.namespace))?;
    let soap = if &*soap_binding.namespace == SOAP_12 {
        Soap::V12
    } else {
        Soap::V11
    };
    let interface = owned(binding.resolve(binding.value("type")));
    let Some(port_type) = lookup(&all.port_types, &interface) else {
        notes.push(format!(
            "Binding {} points to a portType that is not in the WSDL",
            binding.value("name")
        ));
        return Some((interface, soap, vec![]));
    };
    let mut operations = vec![];
    for bound in binding.children_named("operation") {
        let name = bound.value("name");
        let input_name = bound.child("input").map_or("", |one| one.value("name"));
        let same: Vec<&Element> = port_type
            .children_named("operation")
            .filter(|one| one.value("name") == name)
            .collect();
        // With equal names, tell them apart by the name of `input`.
        let described = same
            .iter()
            .find(|one| one.child("input").map_or("", |input| input.value("name")) == input_name)
            .or_else(|| same.first());
        let Some(described) = described else {
            notes.push(format!(
                "Operation {name} is not in the portType, so it was skipped"
            ));
            continue;
        };
        operations.push(operation(all, soap_binding, bound, described, notes));
    }
    Some((interface, soap, operations))
}

/// The three namespaces the WS-Addressing generations use for the `Action` attribute.
pub(super) fn addressing_action(operation: &Element) -> String {
    const SPACES: [&str; 3] = [
        "http://www.w3.org/2006/05/addressing/wsdl",
        "http://www.w3.org/2007/05/addressing/metadata",
        "http://schemas.xmlsoap.org/ws/2004/08/addressing",
    ];
    let input = operation.child("input");
    let found = input.and_then(|input| {
        SPACES
            .iter()
            .find_map(|space| input.attribute_in(space, "Action"))
    });
    found.unwrap_or_default().to_owned()
}

pub(super) fn documentation(element: &Element) -> String {
    element.child_text("documentation").trim().to_owned()
}
