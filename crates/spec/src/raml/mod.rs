//! Read RAML 0.8 and 1.0 by converting to the shape of OpenAPI, keeping the position of everything.

mod expression;
mod include;
mod merge;
mod operation;
mod resource;
mod security;
#[cfg(test)]
mod tests;
mod types;
mod words;

use std::collections::HashMap;

use s1post_exchange::{Beside, Unreadable};

use crate::{
    files::{Files, Issue},
    read::{At, Node, Value},
};

struct Converter<'f> {
    files: &'f mut Files,
    beside: &'f dyn Beside,
    issues: Vec<Issue>,
    /// Version 0.8 has some quite different defaults.
    is_old: bool,
    /// Names written in a library file are understood within that library, such as `kho.`.
    scopes: HashMap<u16, String>,
    types: Named,
    traits: Named,
    resource_types: Named,
    security: Named,
    /// Media type of bodies that do not state one.
    media: Vec<String>,
}

/// In declaration order.
type Named = Vec<(String, Node)>;

/// Convert the root file to OpenAPI. Returns the problems that were skipped.
pub fn convert(files: &mut Files, beside: &dyn Beside) -> Result<Vec<Issue>, Unreadable> {
    let mut converter = Converter {
        is_old: files.text(0).starts_with("#%RAML 0.8"),
        files,
        beside,
        issues: vec![],
        scopes: HashMap::new(),
        types: vec![],
        traits: vec![],
        resource_types: vec![],
        security: vec![],
        media: vec![],
    };
    let root = converter.root()?;
    converter.collect(&root, "");
    converter.media = root
        .strings("mediaType")
        .into_iter()
        .map(str::to_owned)
        .collect();
    if converter.media.is_empty() {
        converter.media.push("application/json".into());
    }
    let api = converter.api(&root);
    let issues = converter.issues;
    files.open_mentioned(0, beside);
    files.convert(api);
    Ok(issues)
}

impl Converter<'_> {
    /// The root file with every `!include` expanded. An Overlay or Extension is applied onto the file it extends.
    fn root(&mut self) -> Result<Node, Unreadable> {
        let mut root = self.expanded_file(0, 0);
        for _ in 0..10 {
            let Some(base) = root.get("extends").and_then(Node::text) else {
                break;
            };
            let file = self.files.open(base, self.beside);
            let file = file.map_err(|reason| {
                Unreadable::new(format!(
                    "this file only extends {base}, and {base} could not be read: {reason}"
                ))
            })?;
            let base = self.expanded_file(file, 0);
            root = merge::over(root.without("extends"), base);
        }
        Ok(root)
    }

    /// Collect the named things of a file and of the libraries it uses.
    fn collect(&mut self, root: &Node, scope: &str) {
        for (alias, library) in named(root.get("uses")) {
            let inner = format!("{scope}{alias}.");
            // With two libraries using each other, names grow forever.
            if inner.matches('.').count() < 10 {
                self.scopes.insert(library.at.file, inner.clone());
                self.collect(&library, &inner);
            }
        }
        for (keys, kind) in [
            (&["types", "schemas"][..], 0),
            (&["traits"], 1),
            (&["resourceTypes"], 2),
            (&["securitySchemes"], 3),
        ] {
            for (name, node) in keys.iter().flat_map(|key| named(root.get(key))) {
                let list = match kind {
                    0 => &mut self.types,
                    1 => &mut self.traits,
                    2 => &mut self.resource_types,
                    _ => &mut self.security,
                };
                list.push((format!("{scope}{name}"), node));
            }
        }
    }

    /// Full name of what `name` refers to inside file `file`.
    fn full_name(&self, list: &Named, name: &str, file: u16) -> Option<String> {
        let mut scope = self.scopes.get(&file).map_or("", String::as_str);
        loop {
            let full = format!("{scope}{name}");
            if list.iter().any(|(known, _)| *known == full) {
                return Some(full);
            }
            if scope.is_empty() {
                return None;
            }
            let outer = scope.trim_end_matches('.').rfind('.');
            scope = outer.map_or("", |at| &scope[..=at]);
        }
    }

    fn api(&mut self, root: &Node) -> Node {
        let at = root.at;
        let mut info = vec![];
        for key in ["title", "version"] {
            info.extend(root.get(key).map(|node| (key, node.clone())));
        }
        info.push(("description", Node::text_at(at, &documentation(root))));
        let schemas = self.all_types(at);
        let security = self.all_security(at);
        let mut entries = vec![
            ("openapi", Node::text_at(at, "3.1.0")),
            ("info", Node::map_at(at, info)),
            ("servers", server(root)),
            ("paths", self.paths(root)),
        ];
        if let Some(ways) = root.get("securedBy") {
            entries.push(("security", self.secured_by(ways)));
        }
        let components = vec![("schemas", schemas), ("securitySchemes", security)];
        entries.push(("components", Node::map_at(at, components)));
        Node::map_at(at, entries)
    }

    fn issue(&mut self, at: At, text: impl Into<String>) {
        self.issues.push(Issue::new(at, text));
    }
}

/// RAML 0.8 writes named things as a list where each element is a mapping.
fn named(node: Option<&Node>) -> Vec<(String, Node)> {
    let groups = match node {
        None => return vec![],
        Some(node) if node.is_map() => std::slice::from_ref(node),
        Some(node) => node.list(),
    };
    let entries = groups.iter().flat_map(Node::entries);
    entries
        .map(|(name, node)| (name.to_string(), node.clone()))
        .collect()
}

fn documentation(root: &Node) -> String {
    let mut text = root.string("description").trim().to_owned();
    for page in root
        .get("documentation")
        .map(Node::list)
        .unwrap_or_default()
    {
        let title = page.string("title").trim();
        if !title.is_empty() {
            text += &format!("\n\n## {title}");
        }
        text += &format!("\n\n{}", page.string("content").trim());
    }
    text.trim().to_owned()
}

fn server(root: &Node) -> Node {
    let Some(base) = root.get("baseUri") else {
        return Node::new(root.at, Value::List(vec![]));
    };
    let text = base.plain().unwrap_or_else(|| base.string("value"));
    let mut url = text.replace("{version}", root.string("version"));
    if !url.contains("://") {
        let is_plain = root.strings("protocols") == ["HTTP"];
        url = format!("{}://{url}", if is_plain { "http" } else { "https" });
    }
    let variables = named(root.get("baseUriParameters"))
        .into_iter()
        .filter(|(name, _)| name != "version")
        .map(|(name, node)| {
            let value = ["default", "example"].iter().find_map(|key| node.get(key));
            let mut entries = vec![];
            entries.extend(value.map(|value| ("default", value.clone())));
            for key in ["enum", "description"] {
                entries.extend(node.get(key).map(|node| (key, node.clone())));
            }
            (name.into(), Node::map_at(node.at, entries))
        });
    let server = Node::map_at(
        base.at,
        vec![
            ("url", Node::text_at(base.at, &url)),
            (
                "variables",
                Node::new(base.at, Value::Map(variables.collect())),
            ),
        ],
    );
    Node::new(base.at, Value::List(vec![server]))
}
