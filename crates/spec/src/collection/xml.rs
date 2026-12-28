//! Write data as XML following the `xml` section of the schema.

use serde_json::Value as Json;

use super::param::plain;
use crate::{
    read::Node,
    schema::{Schemas, Shape, Side},
};

struct Writer<'s, 'a> {
    schemas: &'s Schemas<'a>,
    side: Side,
    out: String,
}

pub(super) fn write<'a>(
    schemas: &Schemas<'a>,
    value: &Json,
    schema: Option<&'a Node>,
    side: Side,
) -> String {
    let nodes: Vec<&Node> = schema.into_iter().collect();
    let shape = schemas.shape_of(value, &nodes, side);
    let mut writer = Writer {
        schemas,
        side,
        out: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n".to_owned(),
    };
    let name = own_name(&shape).or(shape.name).unwrap_or("root");
    if let Json::Array(items) = value {
        // A top-level array still needs a wrapping element, since XML has a single root.
        writer.open(name, &shape, "", 0);
        writer.out += ">\n";
        writer.items(items, name, &shape, 1);
        writer.close(name, &shape, 0);
    } else {
        writer.element(name, value, &shape, 0);
    }
    writer.out.truncate(writer.out.trim_end().len());
    writer.out
}

impl<'a> Writer<'_, 'a> {
    fn element(&mut self, name: &str, value: &Json, shape: &Shape<'a>, depth: usize) {
        let Json::Object(map) = value else {
            self.open(name, shape, "", depth);
            let text = plain(value);
            if text.is_empty() {
                self.out += "/>\n";
                return;
            }
            self.out.push('>');
            self.out += &quick_xml::escape::escape(text);
            self.close(name, shape, 0);
            return;
        };
        let properties = shape.properties();
        let mut attributes = String::new();
        let mut children = vec![];
        let mut text = String::new();
        for (key, value) in map {
            let known = properties.iter().find(|(known, _)| known == key);
            let nodes = known.map_or(vec![], |(_, nodes)| nodes.clone());
            let shape = self.schemas.shape_of(value, &nodes, self.side);
            let name = own_name(&shape).unwrap_or(key);
            let node_type = xml(&shape, "nodeType")
                .and_then(Node::text)
                .unwrap_or_default();
            let is_nested = matches!(value, Json::Object(_) | Json::Array(_));
            if !is_nested && (is_on(&shape, "attribute") || node_type == "attribute") {
                let value = plain(value);
                let value = quick_xml::escape::escape(&value);
                attributes += &format!(" {}=\"{value}\"", full_name(name, &shape));
            } else if !is_nested && matches!(node_type, "text" | "cdata") {
                text += &quick_xml::escape::escape(plain(value));
            } else {
                children.push((name.to_owned(), value, shape));
            }
        }
        self.open(name, shape, &attributes, depth);
        if children.is_empty() && text.is_empty() {
            self.out += "/>\n";
            return;
        }
        self.out.push('>');
        self.out += &text;
        if children.is_empty() {
            self.close(name, shape, 0);
            return;
        }
        self.out.push('\n');
        for (name, value, shape) in children {
            let Json::Array(items) = value else {
                self.element(&name, value, &shape, depth + 1);
                continue;
            };
            if is_on(&shape, "wrapped") {
                self.open(&name, &shape, "", depth + 1);
                self.out += ">\n";
                self.items(items, &name, &shape, depth + 2);
                self.close(&name, &shape, depth + 1);
            } else {
                self.items(items, &name, &shape, depth + 1);
            }
        }
        self.close(name, shape, depth);
    }

    /// Array elements take the name given in `items`, else the array's name.
    fn items(&mut self, items: &[Json], name: &str, shape: &Shape<'a>, depth: usize) {
        let nodes: Vec<&Node> = shape.all("items").filter(|node| node.is_map()).collect();
        for item in items {
            let shape = self.schemas.shape_of(item, &nodes, self.side);
            let name = own_name(&shape).unwrap_or(name).to_owned();
            self.element(&name, item, &shape, depth);
        }
    }

    fn open(&mut self, name: &str, shape: &Shape<'a>, attributes: &str, depth: usize) {
        self.out += &"  ".repeat(depth);
        self.out.push('<');
        self.out += &full_name(name, shape);
        if let Some(space) = xml(shape, "namespace").and_then(Node::text) {
            let prefix = xml(shape, "prefix").and_then(Node::text);
            let prefix = prefix.map_or(String::new(), |prefix| format!(":{prefix}"));
            self.out += &format!(" xmlns{prefix}=\"{}\"", quick_xml::escape::escape(space));
        }
        self.out += attributes;
    }

    fn close(&mut self, name: &str, shape: &Shape<'a>, depth: usize) {
        self.out += &"  ".repeat(depth);
        self.out += &format!("</{}>\n", full_name(name, shape));
    }
}

fn xml<'a>(shape: &Shape<'a>, key: &str) -> Option<&'a Node> {
    shape.all("xml").find_map(|xml| xml.get(key))
}

fn is_on(shape: &Shape, key: &str) -> bool {
    xml(shape, key).is_some_and(|node| node.plain() == Some("true"))
}

fn own_name<'a>(shape: &Shape<'a>) -> Option<&'a str> {
    let name = xml(shape, "name").and_then(Node::plain);
    name.filter(|name| !name.is_empty())
}

fn full_name(name: &str, shape: &Shape) -> String {
    let fits = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':');
    let clean = name.chars().map(|c| if fits(c) { c } else { '_' });
    let mut clean: String = clean.collect();
    if !clean.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        clean.insert(0, '_');
    }
    match xml(shape, "prefix").and_then(Node::text) {
        Some(prefix) if !clean.contains(':') => format!("{prefix}:{clean}"),
        _ => clean,
    }
}
