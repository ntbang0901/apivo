//! Sample requests of the interfaces: one folder per operation or resource.

use std::{collections::HashMap, sync::Arc};

use s1post_store::{Doc, FolderDoc, RequestDoc, Tree};

use super::Converter;

use crate::{
    soapui::{
        expand::Scope,
        requests::Operation,
        rest::{Parameter, join, parameters},
    },
    xml::Element,
};

impl<'a> Converter<'a> {
    pub(super) fn interfaces(&mut self, owner: &str) -> Vec<Tree> {
        let interfaces = self.project.interfaces.clone();
        interfaces
            .into_iter()
            .filter_map(|interface| {
                let name = interface.value("name").to_owned();
                let id = self.id(&format!("{owner} interface {name}"));
                let is_rest = interface.child("resource").is_some()
                    || interface.value("type").eq_ignore_ascii_case("rest");
                let mut children = vec![];
                if is_rest {
                    for resource in interface.children_named("resource") {
                        self.resource(interface, resource, "", &mut vec![], &id, &mut children);
                    }
                } else {
                    for operation in interface.children_named("operation") {
                        children.extend(self.operation_calls(interface, operation, &id));
                    }
                }
                if children.is_empty() {
                    return None;
                }
                Some(folder(
                    id,
                    &name,
                    interface.child_text("description"),
                    children,
                ))
            })
            .collect()
    }

    pub(super) fn leaf(&mut self, owner: &str, doc: RequestDoc) -> Tree {
        Tree {
            id: self.id(&format!("{owner} {}", doc.name)),
            doc: Arc::new(Doc::Request(Box::new(doc))),
            children: vec![],
        }
    }

    fn operation_calls(
        &mut self,
        interface: &'a Element,
        operation: &'a Element,
        owner: &str,
    ) -> Vec<Tree> {
        let name = operation.value("name");
        let calls: Vec<&Element> = operation.children_named("call").collect();
        let id = self.id(&format!("{owner} {name}"));
        let is_alone = calls.len() == 1;
        let children = calls
            .into_iter()
            .map(|call| {
                self.place = name.to_owned();
                let found = Operation {
                    interface,
                    action: operation.value("action"),
                };
                let mut doc = self.soap(call, Some(found), &Scope::default());
                doc.name = if is_alone {
                    name.to_owned()
                } else {
                    format!("{name} – {}", call.value("name"))
                };
                doc.description = call.child_text("description").trim().to_owned();
                self.leaf(&id, doc)
            })
            .collect::<Vec<_>>();
        match is_alone {
            true => children,
            false if children.is_empty() => vec![],
            false => vec![folder(id, name, String::new(), children)],
        }
    }

    fn resource(
        &mut self,
        interface: &'a Element,
        resource: &'a Element,
        parent: &str,
        chain: &mut Vec<&'a Element>,
        owner: &str,
        into: &mut Vec<Tree>,
    ) {
        let path = join(parent, resource.value("path"));
        let name = resource.value("name");
        let id = self.id(&format!("{owner} {path}"));
        chain.push(resource);
        let mut children = vec![];
        let mut taken: HashMap<String, usize> = HashMap::new();
        for method in resource.children_named("method") {
            chain.push(method);
            for call in method.children_named("request") {
                let declared: Vec<Parameter> = parameters(chain);
                let verb = method.value("method");
                self.place = name.to_owned();
                let mut doc = self.rest(
                    call,
                    Some(interface),
                    verb,
                    &path,
                    declared,
                    &Scope::default(),
                );
                let label = match method.children_named("request").count() {
                    1 => method.value("name").to_owned(),
                    _ => format!("{} – {}", method.value("name"), call.value("name")),
                };
                let count = taken.entry(label.clone()).or_default();
                *count += 1;
                doc.name = match *count {
                    1 => label,
                    count => format!("{label} {count}"),
                };
                doc.description = method.child_text("description").trim().to_owned();
                children.push(self.leaf(&id, doc));
            }
            chain.pop();
        }
        for child in resource.children_named("resource") {
            self.resource(interface, child, &path, chain, &id, &mut children);
        }
        chain.pop();
        if !children.is_empty() {
            into.push(folder(
                id,
                name,
                resource.child_text("description"),
                children,
            ));
        }
    }
}

pub(super) fn folder(id: String, name: &str, description: String, children: Vec<Tree>) -> Tree {
    Tree {
        id,
        doc: Arc::new(Doc::Folder(FolderDoc {
            name: name.to_owned(),
            description: description.trim().to_owned(),
            ..FolderDoc::default()
        })),
        children,
    }
}
