//! One operation of a binding, with the messages it sends and receives.

use s1post_exchange::xml::Element;

use super::{Declared, SOAP_11, SOAP_12, addressing_action, documentation};
use crate::{
    wsdl::model::{Fault, Message, Operation, Part, PartContent},
    xsd::{lookup, owned},
};

pub(super) fn operation(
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
        // `soap:header` names which part of the message goes in the envelope header.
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
        notes.push(format!("The WSDL does not declare message {}", name.1));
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
