//! Biểu thức kiểu của RAML, ví dụ `(Cat | Dog)[]`.

use super::Converter;
use crate::read::{At, Node, Value};

const DEEPEST: usize = 50;

impl Converter<'_> {
    /// The schema of a type expression written at `at`.
    pub(super) fn expression(&mut self, text: &str, at: At) -> Node {
        let mut parser = Parser {
            rest: text.trim(),
            at,
            depth: 0,
        };
        let found = parser.any(self);
        match found {
            Some(node) if parser.rest.is_empty() => node,
            _ => {
                self.issue(at, format!("unknown type {text}"));
                Node::map_at(at, vec![])
            }
        }
    }

    fn one_type(&mut self, name: &str, at: At) -> Node {
        let simple = |entries: &[(&'static str, &str)]| {
            let entries = entries
                .iter()
                .map(|(key, value)| (*key, Node::text_at(at, value)));
            Node::map_at(at, entries.collect())
        };
        // A custom type may share its name with a built-in of another version, such as `date`.
        if let Some(full) = self.full_name(&self.types, name, at.file) {
            let pointer = full.replace('~', "~0").replace('/', "~1");
            return simple(&[("$ref", &format!("#/components/schemas/{pointer}"))]);
        }
        match name {
            "any" => simple(&[]),
            "string" | "number" | "integer" | "boolean" | "object" | "array" => {
                simple(&[("type", name)])
            }
            "nil" | "null" => simple(&[("type", "null")]),
            "file" => simple(&[("type", "string"), ("format", "binary")]),
            "date-only" => simple(&[("type", "string"), ("format", "date")]),
            "time-only" | "datetime-only" => simple(&[("type", "string"), ("format", name)]),
            "datetime" => simple(&[("type", "string"), ("format", "date-time")]),
            "date" => simple(&[("type", "string"), ("format", "http-date")]),
            _ => {
                self.issue(at, format!("there is no type named {name}"));
                simple(&[])
            }
        }
    }
}

struct Parser<'t> {
    rest: &'t str,
    at: At,
    depth: usize,
}

impl Parser<'_> {
    fn eat(&mut self, text: &str) -> bool {
        let after = self.rest.trim_start().strip_prefix(text);
        self.rest = after.unwrap_or(self.rest).trim_start();
        after.is_some()
    }

    fn any(&mut self, converter: &mut Converter) -> Option<Node> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return None;
        }
        let mut branches = vec![self.many(converter)?];
        while self.eat("|") {
            branches.push(self.many(converter)?);
        }
        self.depth -= 1;
        if branches.len() == 1 {
            return branches.pop();
        }
        let list = Node::new(self.at, Value::List(branches));
        Some(Node::map_at(self.at, vec![("anyOf", list)]))
    }

    fn many(&mut self, converter: &mut Converter) -> Option<Node> {
        let mut node = if self.eat("(") {
            let inside = self.any(converter)?;
            self.eat(")").then_some(inside)?
        } else {
            let end = self.rest.find(['|', '(', ')', '[', ']', '?']);
            let (name, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
            self.rest = rest;
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            converter.one_type(name, self.at)
        };
        loop {
            if self.eat("[]") {
                let list = Node::text_at(self.at, "array");
                node = Node::map_at(self.at, vec![("type", list), ("items", node)]);
            } else if self.eat("?") {
                let null = Node::map_at(self.at, vec![("type", Node::text_at(self.at, "null"))]);
                let branches = Node::new(self.at, Value::List(vec![node, null]));
                node = Node::map_at(self.at, vec![("anyOf", branches)]);
            } else {
                return Some(node);
            }
        }
    }
}
