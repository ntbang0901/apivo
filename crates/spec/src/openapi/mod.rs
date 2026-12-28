//! Read OpenAPI 3.0, 3.1, 3.2 and Swagger 2.0 into the common model.

mod expect;
mod operation;
mod parts;
mod security;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::{
    files::Issue,
    model::{Api, Contact, Link, Operation, Server, ServerVariable, Tag},
    read::Node,
    refs::Refs,
};

/// The reader, carrying what is declared once for the whole file.
struct Reader<'r, 'a> {
    refs: &'r Refs<'a>,
    is_swagger: bool,
    /// Media types Swagger 2.0 declares for all operations.
    consumes: Vec<&'a str>,
    produces: Vec<&'a str>,
}

pub fn read<'a>(refs: &Refs<'a>) -> Api<'a> {
    let root = refs.files.root();
    let reader = Reader {
        refs,
        is_swagger: root.has("swagger"),
        consumes: root.strings("consumes"),
        produces: root.strings("produces"),
    };
    let none = &Node::EMPTY;
    let info = root.get("info").unwrap_or(none);
    let mut api = Api {
        title: info.string("title").trim(),
        version: info.string("version"),
        description: info.string(if info.has("description") {
            "description"
        } else {
            "summary"
        }),
        docs: docs(root),
        terms: info.string("termsOfService"),
        contact: info.get("contact").map(|contact| Contact {
            name: contact.string("name"),
            url: contact.string("url"),
            email: contact.string("email"),
        }),
        license: info.get("license").map(|license| Link {
            url: license.string("url"),
            text: license.string("name"),
        }),
        servers: if reader.is_swagger {
            vec![swagger_server(root)]
        } else {
            servers(root)
        },
        tags: root.get("tags").map(tags).unwrap_or_default(),
        security: root.get("security").map(security::needs),
        ..Api::default()
    };
    reader.schemes(root, &mut api);
    reader.paths(root, &mut api);
    api
}

impl<'a> Reader<'_, 'a> {
    fn paths(&self, root: &'a Node, api: &mut Api<'a>) {
        for (path, item) in expect::group(root, "paths", &mut api.issues) {
            if path.starts_with(['x', 'X']) && path[1..].starts_with('-') {
                continue;
            }
            if !path.starts_with('/') {
                api.issues.push(Issue::new(
                    item.at,
                    format!("the path {path} must start with /, the app added it"),
                ));
            }
            self.path_item(path, item, &mut api.operations, &mut api.issues);
        }
        for key in ["webhooks", "x-webhooks"] {
            for (name, item) in expect::group(root, key, &mut api.issues) {
                self.path_item(name, item, &mut api.webhooks, &mut api.issues);
            }
        }
        for list in [&mut api.operations, &mut api.webhooks] {
            keep_last(list, &mut api.issues);
        }
    }
}

/// When declared twice the last wins, like every JSON reader.
fn keep_last(operations: &mut Vec<Operation>, issues: &mut Vec<Issue>) {
    let mut last = HashMap::new();
    for (index, one) in operations.iter().enumerate() {
        last.insert((one.method.clone(), one.path), (index, one.at));
    }
    if last.len() == operations.len() {
        return;
    }
    let mut index = 0;
    operations.retain(|one| {
        let (kept, at) = last[&(one.method.clone(), one.path)];
        index += 1;
        if kept + 1 != index {
            let (method, path) = (&one.method, one.path);
            let text = format!("{method} {path} is declared twice, the app used the last one");
            issues.push(Issue::new(at, text));
        }
        kept + 1 == index
    });
}

fn docs(node: &Node) -> Option<Link<'_>> {
    let docs = node.get("externalDocs")?;
    Some(Link {
        url: docs.string("url"),
        text: docs.string("description"),
    })
    .filter(|link| !link.url.is_empty())
}

fn tags(list: &Node) -> Vec<Tag<'_>> {
    list.list().iter().filter_map(tag).collect()
}

fn tag(node: &Node) -> Option<Tag<'_>> {
    // Writing only the name, without `name:`, is a common mistake.
    let name = node.plain().unwrap_or_else(|| node.string("name"));
    let title = ["x-displayName", "summary"]
        .into_iter()
        .map(|key| node.string(key))
        .find(|title| !title.is_empty());
    (!name.is_empty()).then(|| Tag {
        name,
        title: title.unwrap_or(name),
        description: node.string("description"),
        docs: docs(node),
        parent: node.get("parent").and_then(Node::plain),
    })
}

fn servers(node: &Node) -> Vec<Server<'_>> {
    let list = node.get("servers").map(expect::one_or_many);
    let list = list.unwrap_or_default();
    list.iter()
        .filter(|server| !server.string("url").is_empty())
        .map(|server| Server {
            url: server.string("url").trim().to_owned(),
            name: server.string("name"),
            description: server.string("description").trim(),
            variables: server
                .get("variables")
                .map(Node::entries)
                .unwrap_or_default()
                .iter()
                .map(|(name, variable)| ServerVariable {
                    name,
                    value: variable.string("default"),
                    choices: variable.strings("enum"),
                    description: variable.string("description"),
                })
                .collect(),
        })
        .collect()
}

/// Swagger 2.0 splits the address into three fields. With both http and https, https is used.
fn swagger_server(root: &Node) -> Server<'_> {
    let host = root.string("host").trim();
    let base = root.string("basePath").trim();
    let schemes = root.strings("schemes");
    let scheme = match schemes.first() {
        Some(_) if schemes.contains(&"https") => "https",
        Some(first) => first,
        None => "https",
    };
    let slash = if base.is_empty() || base.starts_with('/') {
        ""
    } else {
        "/"
    };
    Server {
        url: match host {
            "" => format!("{slash}{base}"),
            // Some files put the scheme into `host`.
            host if host.contains("://") => format!("{host}{slash}{base}"),
            host => format!("{scheme}://{host}{slash}{base}"),
        },
        ..Server::default()
    }
}
