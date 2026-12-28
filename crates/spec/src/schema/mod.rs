//! JSON Schema as API specs use it: merge its parts, check a value, and build a sample value.

mod check;
pub(crate) mod pattern;
mod sample;
mod shape;
mod strings;
#[cfg(test)]
mod tests;
mod values;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use serde_json::Value as Json;

use crate::{
    files::Issue,
    read::Node,
    refs::{Refs, reference},
};
use pattern::Pattern;
pub use sample::Sampler;
use shape::{Group, is_never, own_types};
pub use shape::{Shape, Type};

/// Which way the value travels, since some fields are only returned by the server or only sent by the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Request,
    Response,
}

impl Side {
    /// This field is absent in this direction.
    fn hides(self, node: &Node) -> bool {
        node.is_on(match self {
            Self::Request => "readOnly",
            Self::Response => "writeOnly",
        })
    }
}

/// All schemas of a spec. Each schema is a `Node` of the file, with no copies.
pub struct Schemas<'a> {
    pub refs: Refs<'a>,
    patterns: RefCell<HashMap<&'a str, Option<Rc<Pattern>>>>,
    issues: RefCell<Vec<Issue>>,
    /// Steps taken by the current check.
    steps: Cell<usize>,
    /// The schema being checked and the value it is checking.
    checking: RefCell<Vec<(*const Node, *const Json)>>,
}

const DEEPEST_NESTING: usize = 64;

impl<'a> Schemas<'a> {
    pub fn new(refs: Refs<'a>) -> Self {
        Self {
            refs,
            patterns: RefCell::default(),
            issues: RefCell::default(),
            steps: Cell::default(),
            checking: RefCell::default(),
        }
    }

    pub fn shape(&self, nodes: &[&'a Node]) -> Shape<'a> {
        let mut shape = Shape::default();
        for node in nodes {
            self.gather(node, &mut shape, 0);
        }
        shape
    }

    /// The shape of an existing value: every `oneOf` or `anyOf` takes the branch the value matches.
    pub fn shape_of(&self, value: &Json, nodes: &[&'a Node], side: Side) -> Shape<'a> {
        let mut shape = self.shape(nodes);
        for _ in 0..DEEPEST_NESTING {
            let Some(group) = shape.groups.pop() else {
                break;
            };
            let mut branches = group.branches.iter();
            let fits = |branch: &&'a Node| self.is_valid(value, &[branch], side);
            if let Some(branch) = branches.find(fits).or(group.branches.first()) {
                let name = reference(branch).map(last_name);
                self.gather(branch, &mut shape, 0);
                shape.name = name.or(shape.name);
            }
        }
        shape
    }

    /// The spec author provided a value.
    pub fn authors(&self, node: &'a Node) -> bool {
        let shape = self.shape(&[node]);
        let keys = [
            "example",
            "examples",
            "x-example",
            "default",
            "const",
            "enum",
        ];
        keys.iter().any(|key| shape.find(key).is_some())
    }

    /// The content is bytes rather than text.
    pub fn is_file(&self, node: &'a Node) -> bool {
        let shape = self.shape(&[node]);
        let is = |key: &str, value: &str| shape.all(key).any(|one| one.plain() == Some(value));
        // OpenAPI 3.1 says a part is a file by giving a media type without an encoding.
        let media = shape.find("contentMediaType").and_then(Node::text);
        let is_media =
            media.is_some_and(|media| !media.contains("json") && !media.starts_with("text/"));
        is("type", "file")
            || is("format", "binary")
            || is("contentEncoding", "binary")
            || is_media && shape.find("contentEncoding").is_none()
    }

    /// Broken `$ref`s met since the last call.
    pub fn take_issues(&self) -> Vec<Issue> {
        self.issues.take()
    }

    fn gather(&self, node: &'a Node, shape: &mut Shape<'a>, depth: usize) {
        if depth > DEEPEST_NESTING {
            return;
        }
        if let Some(name) = reference(node) {
            match self.refs.target(node.at.file, name) {
                Ok(target) if shape.through.contains(&std::ptr::from_ref(target)) => {}
                Ok(target) => {
                    shape.name.get_or_insert(last_name(name));
                    shape.through.push(target);
                    self.gather(target, shape, depth + 1);
                }
                Err(reason) => self.report(Issue::new(node.at, reason)),
            }
        }
        shape.parts.push(node);
        for part in node.get("allOf").map(Node::list).unwrap_or_default() {
            self.gather(part, shape, depth + 1);
        }
        for key in ["oneOf", "anyOf"] {
            let branches = node.get(key).map(Node::list).unwrap_or_default();
            if !branches.is_empty() {
                shape.groups.push(Group {
                    branches,
                    owner: node,
                });
            }
        }
    }

    fn report(&self, issue: Issue) {
        let mut issues = self.issues.borrow_mut();
        if !issues.contains(&issue) {
            issues.push(issue);
        }
    }

    /// `None` when the pattern uses syntax the app does not understand.
    fn pattern(&self, text: &'a str) -> Option<Rc<Pattern>> {
        let mut known = self.patterns.borrow_mut();
        let read = || Pattern::parse(text).map(Rc::new);
        known.entry(text).or_insert_with(read).clone()
    }
}

pub fn last_name(reference: &str) -> &str {
    let last = reference.rsplit(['/', '#']).next().unwrap_or(reference);
    if last.is_empty() { reference } else { last }
}
