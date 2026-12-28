//! Build a valid sample value. The same schema always gives the same value.

mod given;
mod object;

use serde_json::{Value as Json, json};

use super::{Group, Schemas, Shape, Side, Type, is_never, last_name};
use crate::{read::Node, refs::reference};

/// Values in one sample. Enough to show the shape without a body thousands of lines long.
const ROOM: usize = 300;
/// Includes trial values later dropped. Required fields referring to each other can expand into billions.
const MOST_BUILT: usize = 5_000;
/// Beyond this only required fields are filled.
const DEEPEST_OPTIONAL: usize = 7;
const DEEPEST: usize = 32;
/// Trials to pick a `oneOf` branch, for the whole sample.
const MOST_TRIES: usize = 400;
/// Check steps for trial values. Beyond this the first branch is taken without trying.
const MOST_CHECKED: usize = 500_000;
/// Above this `minItems` the sample accepts having too few elements.
const MOST_ITEMS: usize = 200;

pub struct Sampler<'s, 'a> {
    schemas: &'s Schemas<'a>,
    side: Side,
    /// Write type names, such as `<string>`, instead of data.
    names_types: bool,
    /// Schemas being built, so a self-referencing one does not expand forever.
    open: Vec<*const Node>,
    room: usize,
    built: usize,
    tries: usize,
    checked: usize,
    turn: usize,
    depth: usize,
    /// The value just built lacks a required part because the schema loops back to itself. An optional field holding
    /// it is better left out.
    is_cut: bool,
}

/// The field that says what kind the object is, and its value.
type Tag = (String, String);

impl<'s, 'a> Sampler<'s, 'a> {
    pub fn new(schemas: &'s Schemas<'a>, side: Side, names_types: bool) -> Self {
        Self {
            schemas,
            side,
            names_types,
            open: vec![],
            room: ROOM,
            built: 0,
            tries: MOST_TRIES,
            checked: 0,
            turn: 0,
            depth: 0,
            is_cut: false,
        }
    }

    pub fn sample(&mut self, node: &'a Node) -> Json {
        self.room = ROOM;
        self.built = 0;
        self.tries = MOST_TRIES;
        self.checked = 0;
        self.is_cut = false;
        self.value(&[node], true).unwrap_or(Json::Null)
    }

    /// `None` means the field can and should be left empty. `must` requires a value at any cost.
    fn value(&mut self, nodes: &[&'a Node], must: bool) -> Option<Json> {
        self.room = self.room.saturating_sub(1);
        self.built += 1;
        let shape = self.schemas.shape(nodes);
        let is_open = self.is_open(&shape);
        // With several branches one may still not loop back here.
        let has_way_out = must && !shape.groups.is_empty();
        let is_too_far = self.depth > DEEPEST || self.built > MOST_BUILT;
        if is_too_far || is_open && !has_way_out {
            if !must {
                return None;
            }
            let value = smallest(&shape);
            self.is_cut |= !self.schemas.is_valid(&value, nodes, self.side);
            return Some(value);
        }
        self.depth += 1;
        let was_cut = std::mem::take(&mut self.is_cut);
        let value = self.build(shape, nodes, None);
        self.depth -= 1;
        let is_dropped = self.is_cut && !must;
        self.is_cut = was_cut || self.is_cut && must;
        (!is_dropped).then_some(value)
    }

    fn is_open(&self, shape: &Shape<'a>) -> bool {
        shape.through.iter().any(|one| self.open.contains(one))
    }

    fn build(&mut self, mut shape: Shape<'a>, nodes: &[&'a Node], tag: Option<Tag>) -> Json {
        if let Some(value) = self.given(&shape, nodes) {
            return value;
        }
        if shape.groups.is_empty() {
            return self.leaf(&shape, tag);
        }
        let group = shape.groups.remove(0);
        let mut first = None;
        for branch in self.in_order(group) {
            self.is_cut = false;
            let mut next = shape.clone();
            let tag = tag_of(group.owner, reference(branch)).or_else(|| tag.clone());
            // The XML name and the discriminator name belong to the chosen branch.
            next.name = reference(branch).map(last_name).or(next.name);
            self.schemas.gather(branch, &mut next, 0);
            let value = self.build(next, nodes, tag);
            if self.names_types || self.tries == 0 || self.checked > MOST_CHECKED {
                return value;
            }
            self.tries -= 1;
            let is_valid = self.schemas.is_valid(&value, nodes, self.side);
            self.checked += self.schemas.steps.get();
            if is_valid {
                return value;
            }
            first.get_or_insert(value);
        }
        first.unwrap_or(Json::Null)
    }

    /// Branches that are only `null` or loop back to a schema being built come last.
    fn in_order(&self, group: Group<'a>) -> Vec<&'a Node> {
        let mut branches: Vec<&Node> = group.branches.iter().collect();
        branches.retain(|branch| !is_never(branch));
        branches.sort_by_cached_key(|branch| {
            let shape = self.schemas.shape(&[branch]);
            let is_null = shape.types() == [Type::Null];
            (self.is_open(&shape), is_null)
        });
        branches
    }

    fn leaf(&mut self, shape: &Shape<'a>, tag: Option<Tag>) -> Json {
        let Some(kind) = shape.main_type() else {
            let is_whole = self.depth <= 1;
            return if is_whole {
                json!({})
            } else {
                self.name_or("any", json!("string"))
            };
        };
        let depth = self.open.len();
        self.open.extend(&shape.through);
        let value = match kind {
            Type::Null => Json::Null,
            Type::Boolean => self.name_or("boolean", json!(self.turn.is_multiple_of(2))),
            Type::Integer => self.name_or("integer", Schemas::sample_integer(shape, self.turn)),
            Type::Number => self.name_or("number", Schemas::sample_number(shape, self.turn)),
            Type::String => {
                let format = shape
                    .find("format")
                    .and_then(Node::text)
                    .unwrap_or("string");
                let text = self.schemas.sample_string(shape, self.turn);
                self.name_or(format, text.into())
            }
            Type::Array => self.array(shape),
            Type::Object => self.object(shape, tag),
        };
        self.open.truncate(depth);
        value
    }

    fn name_or(&self, name: &str, value: Json) -> Json {
        if self.names_types {
            return format!("<{name}>").into();
        }
        value
    }
}

/// The smallest value of the right type, used when going deeper is impossible.
fn smallest(shape: &Shape) -> Json {
    let types = shape.types();
    if types.contains(&Type::Null) {
        return Json::Null;
    }
    match shape.main_type() {
        Some(Type::Array) => json!([]),
        Some(Type::Boolean) => json!(true),
        Some(Type::Integer | Type::Number) => json!(1),
        Some(Type::String) => json!("string"),
        Some(Type::Null) => Json::Null,
        Some(Type::Object) | None => json!({}),
    }
}

/// When the schema is chosen through a `oneOf` with a `discriminator`.
fn tag_of(owner: &Node, reference: Option<&str>) -> Option<Tag> {
    tag_name(owner, Some(last_name(reference?)))
}

/// Name of schema `name` in the discriminator that `owner` declares.
fn tag_name(owner: &Node, name: Option<&str>) -> Option<Tag> {
    let discriminator = owner.get("discriminator")?;
    // Swagger 2.0 gives the field name directly.
    let property = discriminator
        .text()
        .or_else(|| discriminator.get("propertyName")?.text())?;
    let name = name?;
    let mapping = discriminator
        .get("mapping")
        .map(Node::entries)
        .unwrap_or_default();
    let known = mapping.iter().find(|(_, target)| {
        target
            .text()
            .is_some_and(|target| last_name(target) == name)
    });
    let value = known.map_or(name, |(key, _)| key);
    Some((property.to_owned(), value.to_owned()))
}
