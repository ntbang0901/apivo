//! RAML type declarations into JSON Schema.

use super::{Converter, named};
use crate::read::{At, Node, Value};

/// Facets with the same name and meaning on both sides.
const SAME: [&str; 18] = [
    "enum",
    "default",
    "description",
    "minLength",
    "maxLength",
    "pattern",
    "minimum",
    "maximum",
    "multipleOf",
    "minItems",
    "maxItems",
    "uniqueItems",
    "minProperties",
    "maxProperties",
    "xml",
    "readOnly",
    "writeOnly",
    "format",
];

const DEEPEST: usize = 60;

impl Converter<'_> {
    pub(super) fn all_types(&mut self, at: At) -> Node {
        let mut entries = vec![];
        for (name, node) in self.types.clone() {
            // A type declared in `types` that says nothing is a string, unless it has fields.
            let schema = self.schema(&node, "string", 0);
            entries.push((name.into(), schema));
        }
        Node::new(at, Value::Map(entries))
    }

    /// `fallback` is the type when the declaration states none.
    pub(super) fn schema(&mut self, node: &Node, fallback: &str, depth: usize) -> Node {
        let at = node.at;
        if depth > DEEPEST {
            return Node::map_at(at, vec![]);
        }
        // A JSON Schema in its own file.
        if node.is_map() && self.files.is_json(at.file) {
            return node.clone();
        }
        match &node.value {
            Value::Text(text) => self.written_schema(text, at),
            Value::List(items) => self.joined(items, at, depth),
            Value::Map(_) => self.declared(node, fallback, depth),
            _ => match fallback {
                "" => Node::map_at(at, vec![]),
                name => Node::map_at(at, vec![("type", Node::text_at(at, name))]),
            },
        }
    }

    fn written_schema(&mut self, text: &str, at: At) -> Node {
        let start = text.trim_start();
        if start.starts_with('{') {
            return match self.files.open_text(text, at) {
                Ok(file) => self.files.file(file).clone(),
                Err(issue) => {
                    self.issue(at, format!("JSON Schema syntax error: {}", issue.text));
                    Node::map_at(at, vec![])
                }
            };
        }
        // XSD is not read, so all that is known is that there is a body.
        if start.starts_with('<') {
            return Node::map_at(at, vec![]);
        }
        self.expression(text, at)
    }

    /// A type inheriting from several types.
    fn joined(&mut self, items: &[Node], at: At, depth: usize) -> Node {
        let mut parts: Vec<Node> = vec![];
        for item in items {
            parts.push(self.schema(item, "", depth + 1));
        }
        Node::map_at(at, vec![("allOf", Node::new(at, Value::List(parts)))])
    }

    fn declared(&mut self, node: &Node, fallback: &str, depth: usize) -> Node {
        let at = node.at;
        let base = node.get("type").or_else(|| node.get("schema"));
        let mut entries: Vec<(Box<str>, Node)> = match base {
            Some(base) => {
                let schema = self.schema(base, "", depth + 1);
                // `$ref` in a JSON Schema resolves from its own root, so it must be a separate part.
                if self.files.is_json(schema.at.file) {
                    let list = Node::new(at, Value::List(vec![schema]));
                    vec![("allOf".into(), list)]
                } else if let Value::Map(entries) = schema.value {
                    entries
                } else {
                    vec![]
                }
            }
            None => {
                let kind = if node.has("properties") {
                    "object"
                } else if node.has("items") {
                    "array"
                } else {
                    fallback
                };
                let known = (!kind.is_empty()).then(|| ("type".into(), Node::text_at(at, kind)));
                known.into_iter().collect()
            }
        };
        for key in SAME {
            if let Some(value) = node.get(key) {
                entries.push((key.into(), value.clone()));
            }
        }
        if let Some(items) = node.get("items") {
            entries.push(("items".into(), self.schema(items, "", depth + 1)));
        }
        let example = examples(node).into_iter().next();
        entries.extend(example.map(|(_, value)| ("example".into(), value)));
        // In RAML 0.8, `repeat` means it can be sent several times.
        if node.is_on("repeat") {
            let one = Node::new(at, Value::Map(std::mem::take(&mut entries)));
            entries.push(("type".into(), Node::text_at(at, "array")));
            entries.push(("items".into(), one));
        }
        if let Some(properties) = node.get("properties") {
            self.properties(properties, &mut entries, depth);
        }
        if let Some(more) = node.get("additionalProperties") {
            entries.push(("additionalProperties".into(), more.clone()));
        }
        entries.extend(self.discriminator(node));
        Node::new(at, Value::Map(entries))
    }

    fn properties(&mut self, node: &Node, entries: &mut Vec<(Box<str>, Node)>, depth: usize) {
        let mut properties = vec![];
        let mut patterns = vec![];
        let mut required = vec![];
        for (name, declared) in named(Some(node)) {
            let schema = self.schema(&declared, "string", depth + 1);
            let pattern = name
                .strip_prefix('/')
                .and_then(|rest| rest.strip_suffix('/'));
            match pattern {
                Some("") => {
                    entries.push(("additionalProperties".into(), schema));
                    continue;
                }
                Some(pattern) => {
                    patterns.push((pattern.into(), schema));
                    continue;
                }
                None => {}
            }
            let (name, is_required) = presence(&name, &declared, true);
            if is_required {
                required.push(Node::text_at(declared.at, name));
            }
            properties.push((name.into(), schema));
        }
        let at = node.at;
        for (key, list) in [("properties", properties), ("patternProperties", patterns)] {
            if !list.is_empty() {
                entries.push((key.into(), Node::new(at, Value::Map(list))));
            }
        }
        if !required.is_empty() {
            entries.push(("required".into(), Node::new(at, Value::List(required))));
        }
    }

    /// RAML puts the discriminator on the parent type and its value on the child.
    fn discriminator(&self, node: &Node) -> Option<(Box<str>, Node)> {
        let at = node.at;
        if let Some(name) = node.get("discriminator") {
            let entries = vec![("propertyName", name.clone())];
            return Some(("discriminator".into(), Node::map_at(at, entries)));
        }
        let value = node.get("discriminatorValue")?;
        let mut parent = node.get("type").and_then(Node::text).map(str::to_owned);
        for _ in 0..10 {
            let full = self.full_name(&self.types, parent.as_deref()?, at.file)?;
            let (_, declared) = self.types.iter().find(|(name, _)| *name == full)?;
            if let Some(name) = declared.get("discriminator").and_then(Node::plain) {
                let only = Node::map_at(at, vec![("const", value.clone())]);
                let part = Node::map_at(
                    at,
                    vec![("properties", Node::map_at(at, vec![(name, only)]))],
                );
                return Some(("allOf".into(), Node::new(at, Value::List(vec![part]))));
            }
            parent = declared.get("type").and_then(Node::text).map(str::to_owned);
        }
        None
    }
}

/// The real name and whether it is required. `name?` is optional unless `required` is stated.
pub(super) fn presence<'n>(name: &'n str, node: &Node, by_default: bool) -> (&'n str, bool) {
    if let Some(is_required) = node.flag("required") {
        return (name, is_required);
    }
    match name.strip_suffix('?') {
        Some(name) => (name, false),
        None => (name, by_default),
    }
}

/// The examples and their names. An unnamed example has an empty name.
pub(super) fn examples(node: &Node) -> Vec<(String, Node)> {
    let mut found = vec![];
    if let Some(one) = node
        .get("example")
        .filter(|one| !matches!(one.value, Value::Null))
    {
        found.push((String::new(), bare(one)));
    }
    if let Some(many) = node.get("examples") {
        let named = many
            .entries()
            .iter()
            .map(|(name, one)| (name.to_string(), bare(one)));
        found.extend(named);
        found.extend(many.list().iter().map(|one| (String::new(), bare(one))));
    }
    found
}

/// An example may be wrapped to add a description, in which case the value is in `value`.
fn bare(node: &Node) -> Node {
    let extra = ["value", "strict", "displayName", "description"];
    let is_wrapped = node.has("value")
        && node
            .entries()
            .iter()
            .all(|(key, _)| extra.contains(&&**key) || key.starts_with('('));
    let inside = node.get("value").filter(|_| is_wrapped);
    inside.unwrap_or(node).clone()
}
