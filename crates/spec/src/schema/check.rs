use std::collections::HashSet;

use serde_json::Value as Json;

use super::{
    Schemas, Side, Type, own_types,
    values::{is_about_items, is_same, is_type, number},
};
use crate::{
    read::{Node, Value},
    refs::reference,
};

const DEEPEST: usize = 100;
/// A few schemas referring to each other can make billions of paths. Reaching this without a failure counts as valid.
const MOST_STEPS: usize = 200_000;

/// The first place that does not match the schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// Path to that place, for example `["items", "0", "id"]`.
    pub path: Vec<String>,
    /// The schema keyword that was violated.
    pub rule: &'static str,
}

pub(super) type Checked = Result<(), Mismatch>;

pub(super) fn broken(rule: &'static str) -> Checked {
    Err(Mismatch { path: vec![], rule })
}

impl<'a> Schemas<'a> {
    /// Check a value against the keywords the app understands. Unknown keywords and `format` do not fail a value.
    pub fn check(&self, value: &Json, node: &'a Node, side: Side) -> Checked {
        self.steps.set(0);
        self.checked(value, node, side, 0)
    }

    pub fn is_valid(&self, value: &Json, nodes: &[&'a Node], side: Side) -> bool {
        nodes
            .iter()
            .all(|node| self.check(value, node, side).is_ok())
    }

    fn checked(&self, value: &Json, node: &'a Node, side: Side, depth: usize) -> Checked {
        self.steps.set(self.steps.get() + 1);
        if depth > DEEPEST || self.steps.get() > MOST_STEPS {
            return Ok(());
        }
        if !node.is_map() {
            return match node.value {
                Value::Bool(false) => broken("false"),
                _ => Ok(()),
            };
        }
        let deeper = |value: &Json, node: &'a Node| self.checked(value, node, side, depth + 1);
        if reference(node).is_some()
            && let Ok(target) = self.refs.follow(node)
        {
            let place = (std::ptr::from_ref(target), std::ptr::from_ref(value));
            // A schema referring to itself for the same value adds nothing.
            if !self.checking.borrow().contains(&place) {
                self.checking.borrow_mut().push(place);
                let found = deeper(value, target);
                self.checking.borrow_mut().pop();
                found?;
            }
        }
        let types = own_types(node);
        if !types.is_empty() && !types.iter().any(|one| is_type(value, *one)) {
            return broken("type");
        }
        // `enum: [1, 2]` on a string field means forgotten quotes.
        let is_loose = types.contains(&Type::String);
        if let Some(values) = node.get("enum")
            && !values.list().is_empty()
            && !is_about_items(&types, values)
            && !values
                .list()
                .iter()
                .any(|one| is_same(value, one, is_loose))
            && !(value.is_null() && types.contains(&Type::Null))
        {
            return broken("enum");
        }
        if let Some(only) = node.get("const")
            && !is_same(value, only, is_loose)
        {
            return broken("const");
        }
        for part in list(node, "allOf") {
            deeper(value, part)?;
        }
        let fitting = |key| {
            let fits = |part: &&'a Node| deeper(value, part).is_ok();
            list(node, key).iter().filter(fits).count()
        };
        if !list(node, "anyOf").is_empty() && fitting("anyOf") == 0 {
            return broken("anyOf");
        }
        if !list(node, "oneOf").is_empty() && fitting("oneOf") != 1 {
            return broken("oneOf");
        }
        if let Some(not) = node.get("not")
            && deeper(value, not).is_ok()
        {
            return broken("not");
        }
        if let Some(condition) = node.get("if") {
            let next = if deeper(value, condition).is_ok() {
                "then"
            } else {
                "else"
            };
            if let Some(next) = node.get(next) {
                deeper(value, next)?;
            }
        }
        match value {
            Json::Number(_) => number(value, node),
            Json::String(text) => self.string(text, node),
            Json::Array(items) => self.array(items, node, side, depth),
            Json::Object(map) => self.object(map, node, side, depth),
            _ => Ok(()),
        }
    }

    fn string(&self, text: &str, node: &'a Node) -> Checked {
        let length = text.chars().count();
        if node.count("minLength").is_some_and(|least| length < least) {
            return broken("minLength");
        }
        if node.count("maxLength").is_some_and(|most| length > most) {
            return broken("maxLength");
        }
        let pattern = node.get("pattern").and_then(Node::text);
        let pattern = pattern.and_then(|text| self.pattern(text));
        if pattern.is_some_and(|pattern| !pattern.matches(text)) {
            return broken("pattern");
        }
        Ok(())
    }

    fn array(&self, items: &[Json], node: &'a Node, side: Side, depth: usize) -> Checked {
        if node
            .count("minItems")
            .is_some_and(|least| items.len() < least)
        {
            return broken("minItems");
        }
        if node
            .count("maxItems")
            .is_some_and(|most| items.len() > most)
        {
            return broken("maxItems");
        }
        if node.is_on("uniqueItems") {
            let mut seen = HashSet::new();
            if !items.iter().all(|item| seen.insert(item.to_string())) {
                return broken("uniqueItems");
            }
        }
        for (index, item) in items.iter().enumerate() {
            if let Some(schema) = item_schema(node, index) {
                self.checked(item, schema, side, depth + 1)
                    .map_err(|error| inside(error, index.to_string()))?;
            }
        }
        if let Some(wanted) = node.get("contains")
            && !items
                .iter()
                .any(|item| self.checked(item, wanted, side, depth + 1).is_ok())
        {
            return broken("contains");
        }
        Ok(())
    }

    fn object(
        &self,
        map: &serde_json::Map<String, Json>,
        node: &'a Node,
        side: Side,
        depth: usize,
    ) -> Checked {
        let properties = node.get("properties");
        let hidden = |name: &str| {
            let schema = properties.and_then(|all| all.get(name));
            schema.is_some_and(|schema| self.is_hidden(&[schema], side))
        };
        for name in list(node, "required").iter().filter_map(Node::plain) {
            if !map.contains_key(name) && !hidden(name) {
                return broken("required").map_err(|error| inside(error, name.to_owned()));
            }
        }
        if node
            .count("minProperties")
            .is_some_and(|least| map.len() < least)
        {
            return broken("minProperties");
        }
        if node
            .count("maxProperties")
            .is_some_and(|most| map.len() > most)
        {
            return broken("maxProperties");
        }
        for (name, value) in map {
            let deeper = |schema: &'a Node| {
                self.checked(value, schema, side, depth + 1)
                    .map_err(|error| inside(error, name.clone()))
            };
            let mut is_declared = false;
            if let Some(schema) = properties.and_then(|all| all.get(name)) {
                is_declared = true;
                deeper(schema)?;
            }
            for (pattern, schema) in entries(node, "patternProperties") {
                if self.pattern(pattern).is_some_and(|one| one.matches(name)) {
                    is_declared = true;
                    deeper(schema)?;
                }
            }
            if !is_declared && let Some(schema) = node.get("additionalProperties") {
                if matches!(schema.value, Value::Bool(false)) {
                    return Err(inside(
                        Mismatch {
                            path: vec![],
                            rule: "additionalProperties",
                        },
                        name.clone(),
                    ));
                }
                deeper(schema)?;
            }
            if let Some(schema) = node.get("propertyNames") {
                self.checked(&Json::String(name.clone()), schema, side, depth + 1)?;
            }
        }
        for (name, needed) in entries(node, "dependentRequired") {
            let is_missing = |one: &Node| one.plain().is_some_and(|one| !map.contains_key(one));
            if map.contains_key(&**name) && needed.list().iter().any(is_missing) {
                return broken("dependentRequired");
            }
        }
        Ok(())
    }

    /// A field meant only for the other direction, even when said by a referenced schema.
    pub fn is_hidden(&self, nodes: &[&'a Node], side: Side) -> bool {
        let hides = |node: &&'a Node| {
            side.hides(node)
                || reference(node).is_some()
                    && self.refs.follow(node).is_ok_and(|node| side.hides(node))
        };
        nodes.iter().any(hides)
    }
}

fn inside(mut error: Mismatch, step: String) -> Mismatch {
    error.path.insert(0, step);
    error
}

fn list<'a>(node: &'a Node, key: &str) -> &'a [Node] {
    node.get(key).map(Node::list).unwrap_or_default()
}

fn entries<'a>(node: &'a Node, key: &str) -> &'a [(Box<str>, Node)] {
    node.get(key).map(Node::entries).unwrap_or_default()
}

/// Schema of element `index`, in both the new and the old notation (`items` as a list).
pub(super) fn item_schema(node: &Node, index: usize) -> Option<&Node> {
    let items = node.get("items");
    let places = node.get("prefixItems").or(items).map(Node::list);
    if let Some(schema) = places.and_then(|places| places.get(index)) {
        return Some(schema);
    }
    let rest = items.filter(|items| items.list().is_empty());
    rest.or_else(|| node.get("additionalItems"))
}
