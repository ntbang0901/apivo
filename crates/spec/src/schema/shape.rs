use std::collections::HashMap;

use crate::{
    read::{Node, Value},
    refs::reference,
};

/// The constraints on one value, after following `$ref` and opening `allOf`.
#[derive(Clone, Default)]
pub struct Shape<'a> {
    pub parts: Vec<&'a Node>,
    /// Name of the first schema reached through `$ref`.
    pub name: Option<&'a str>,
    /// Schemas already visited, to detect loops.
    pub(super) through: Vec<*const Node>,
    pub(super) groups: Vec<Group<'a>>,
}

/// One `oneOf` or `anyOf`.
#[derive(Clone, Copy)]
pub(super) struct Group<'a> {
    pub branches: &'a [Node],
    pub owner: &'a Node,
}

impl<'a> Shape<'a> {
    /// The first value of a key among the parts.
    pub fn find(&self, key: &str) -> Option<&'a Node> {
        self.parts.iter().find_map(|part| part.get(key))
    }

    pub fn all(&self, key: &str) -> impl Iterator<Item = &'a Node> {
        self.parts.iter().filter_map(move |part| part.get(key))
    }

    /// Allowed types. Empty means any.
    pub fn types(&self) -> Vec<Type> {
        let mut allowed: Option<Vec<Type>> = None;
        for part in &self.parts {
            let types = own_types(part);
            if types.is_empty() {
                continue;
            }
            allowed = Some(match allowed {
                None => types,
                Some(known) => known
                    .into_iter()
                    .filter_map(|one| {
                        let fits = |other: &&Type| one.accepts(**other) || other.accepts(one);
                        let other = types.iter().find(fits)?;
                        Some(if one.accepts(*other) { *other } else { one })
                    })
                    .collect(),
            });
        }
        allowed.unwrap_or_default()
    }

    /// Type to build a sample with, guessed from other keys when not stated.
    pub fn main_type(&self) -> Option<Type> {
        let types = self.types();
        let known = types.iter().find(|one| **one != Type::Null);
        known.or(types.first()).copied().or_else(|| {
            let guesses: [(&[&str], Type); 4] = [
                (
                    &["properties", "additionalProperties", "patternProperties"],
                    Type::Object,
                ),
                (&["items", "prefixItems", "minItems"], Type::Array),
                (
                    &["pattern", "minLength", "maxLength", "format"],
                    Type::String,
                ),
                (&["minimum", "maximum", "multipleOf"], Type::Number),
            ];
            let has = |keys: &[&str]| keys.iter().any(|key| self.find(key).is_some());
            let guess = guesses.into_iter().find(|(keys, _)| has(keys));
            guess.map(|(_, kind)| kind)
        })
    }

    /// Fields declared by any part, in order of appearance, with every schema that describes them.
    pub fn properties(&self) -> Vec<(&'a str, Vec<&'a Node>)> {
        let mut found: Vec<(&str, Vec<&Node>)> = vec![];
        let mut places: HashMap<&str, usize> = HashMap::new();
        for (name, node) in self.all("properties").flat_map(Node::entries) {
            let at = *places.entry(name).or_insert_with(|| {
                found.push((name, vec![]));
                found.len() - 1
            });
            found[at].1.push(node);
        }
        found
    }

    pub fn requires(&self, name: &str) -> bool {
        self.all("required")
            .any(|names| names.list().iter().any(|one| one.plain() == Some(name)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Null,
    Boolean,
    Integer,
    Number,
    String,
    Array,
    Object,
}

impl Type {
    /// Also accept non-standard names whose meaning is clear.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "null" => Self::Null,
            "boolean" | "bool" => Self::Boolean,
            "integer" | "int" | "int32" | "int64" | "long" => Self::Integer,
            "number" | "float" | "double" | "decimal" => Self::Number,
            "string" | "file" | "date" | "datetime" | "date-time" | "uuid" => Self::String,
            "array" => Self::Array,
            "object" => Self::Object,
            _ => return None,
        })
    }

    fn accepts(self, other: Self) -> bool {
        self == other || (self == Self::Number && other == Self::Integer)
    }
}

/// Types stated on this part itself, including OpenAPI 3.0 `nullable`.
pub(super) fn own_types(node: &Node) -> Vec<Type> {
    // Before OpenAPI 3.1 anything next to `$ref` is ignored, so some specs have a wrong `type` there.
    if reference(node).is_some() {
        return vec![];
    }
    let mut types: Vec<Type> = vec![];
    for name in node.strings("type") {
        match Type::parse(name) {
            Some(one) => types.push(one),
            // An unknown name gives nothing to restrict by.
            None => return vec![],
        }
    }
    let may_be_null = node.is_on("nullable") || node.is_on("x-nullable");
    if may_be_null && !types.is_empty() && !types.contains(&Type::Null) {
        types.push(Type::Null);
    }
    types
}

/// The `false` schema accepts no value.
pub(super) fn is_never(node: &Node) -> bool {
    matches!(node.value, Value::Bool(false))
}
