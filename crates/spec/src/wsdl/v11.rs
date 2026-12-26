//! WSDL 1.1.

use std::collections::HashMap;

use s1post_exchange::xml::Element;

use super::{
    model::{Api, Fault, Message, Operation, Part, PartContent, Port, Soap},
    policy::Policies,
};
use crate::xsd::{Name, Sources, WSDL_11, lookup, owned};

const SOAP_11: &str = "http://schemas.xmlsoap.org/wsdl/soap/";
const SOAP_12: &str = "http://schemas.xmlsoap.org/wsdl/soap12/";

/// Những khai báo của mọi file, tra theo tên đầy đủ.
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
                    "Port {} trỏ tới binding không có trong WSDL nên bị bỏ",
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
                    "Port {} không gọi bằng SOAP nên app bỏ qua",
                    port.value("name")
                )),
            }
        }
    }
    api
}

/// WSDL chỉ tả giao diện, không khai địa chỉ: vẫn dựng request, địa chỉ để người dùng điền.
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
            .push("WSDL không khai địa chỉ dịch vụ. Điền địa chỉ vào biến baseUrl".into());
    }
}

/// `None` khi binding không dùng SOAP.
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
            "Binding {} trỏ tới portType không có trong WSDL",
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
        // Cùng tên thì phân biệt bằng tên của `input`.
        let described = same
            .iter()
            .find(|one| one.child("input").map_or("", |input| input.value("name")) == input_name)
            .or_else(|| same.first());
        let Some(described) = described else {
            notes.push(format!(
                "Operation {name} không có trong portType nên bị bỏ"
            ));
            continue;
        };
        operations.push(operation(all, soap_binding, bound, described, notes));
    }
    Some((interface, soap, operations))
}

fn operation(
    all: &Declared,
    soap_binding: &Element,
    bound: &Element,
    described: &Element,
    notes: &mut Vec<String>,
) -> Operation {
    let name = bound.value("name").to_owned();
    let call = bound
        .elements()
        .find(|one| one.name == "operation" && [SOAP_11, SOAP_12].contains(&&*one.namespace));
    let style = match call.map_or("", |one| one.value("style")) {
        "" => soap_binding.value("style"),
        style => style,
    };
    let body_of = |side: &str| {
        let side = bound.child(side)?;
        side.elements().find(|one| one.name == "body")
    };
    let encoded = body_of("input").is_some_and(|body| body.value("use") == "encoded");
    let mut read_side = |side: &str| {
        let message = described.child(side)?;
        let parts = parts_of(all, message, notes)?;
        let body = body_of(side);
        let namespace = body.map_or("", |body| body.value("namespace"));
        let mut read = Message {
            namespace: match namespace {
                "" => message.resolve(message.value("message")).0.to_string(),
                namespace => namespace.to_owned(),
            },
            ..Message::default()
        };
        // `soap:header` kể ra phần nào của message đi ở đầu phong bì.
        let mut in_header = vec![];
        if let Some(bound_side) = bound.child(side) {
            for header in bound_side.children_named("header") {
                let owner = owned(header.resolve(header.value("message")));
                let part = header.value("part");
                if let Some(found) =
                    lookup(&all.messages, &owner).and_then(|message| part_of(message, part))
                {
                    read.headers.push(found);
                }
                if owner == owned(message.resolve(message.value("message"))) {
                    in_header.push(part.to_owned());
                }
            }
        }
        let listed = body.and_then(|body| body.attribute("parts"));
        read.body = parts
            .into_iter()
            .filter(|part| !in_header.contains(&part.name))
            .filter(|part| {
                listed.is_none_or(|listed| listed.split_whitespace().any(|one| one == part.name))
            })
            .collect();
        Some(read)
    };
    let input = read_side("input").unwrap_or_default();
    let output = read_side("output");
    let faults = described
        .children_named("fault")
        .filter_map(|fault| {
            Some(Fault {
                name: fault.value("name").to_owned(),
                parts: parts_of(all, fault, notes)?,
            })
        })
        .collect();
    Operation {
        documentation: documentation(described),
        action: call.map_or("", |one| one.value("soapAction")).to_owned(),
        addressing_action: addressing_action(described),
        rpc: style == "rpc",
        encoded,
        input,
        output,
        faults,
        name,
    }
}

fn parts_of(all: &Declared, reference: &Element, notes: &mut Vec<String>) -> Option<Vec<Part>> {
    let name = owned(reference.resolve(reference.value("message")));
    let Some(message) = lookup(&all.messages, &name) else {
        notes.push(format!("WSDL không khai message {}", name.1));
        return None;
    };
    Some(
        message
            .children_named("part")
            .filter_map(read_part)
            .collect(),
    )
}

fn part_of(message: &Element, name: &str) -> Option<Part> {
    let found = message
        .children_named("part")
        .find(|part| part.value("name") == name)?;
    read_part(found)
}

fn read_part(part: &Element) -> Option<Part> {
    let content = match (part.value("element"), part.value("type")) {
        ("", "") => return None,
        ("", kind) => PartContent::Type(owned(part.resolve(kind))),
        (element, _) => PartContent::Element(owned(part.resolve(element))),
    };
    Some(Part {
        name: part.value("name").to_owned(),
        content,
    })
}

/// Ba không gian tên mà các đời WS-Addressing dùng cho thuộc tính `Action`.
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
