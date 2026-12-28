//! XML Schema of WSDL and WADL: gather declarations from several files, then build sample XML.

mod content;
mod load;
mod prefixes;
mod sample;
#[cfg(test)]
mod tests;
mod values;

use std::collections::HashMap;

use s1post_exchange::xml::Element;

pub use load::{Sources, WADL, WSDL_11, WSDL_20, load};
pub use sample::{Sampler, Shape};

pub const XSD: &str = "http://www.w3.org/2001/XMLSchema";
pub const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
pub const SOAP_ENCODING: &str = "http://schemas.xmlsoap.org/soap/encoding/";

/// Namespace and name.
pub type Name = (String, String);

/// What one `<schema>` element decides for every declaration inside it.
#[derive(Clone, Copy)]
pub struct Unit<'a> {
    pub namespace: &'a str,
    qualified_elements: bool,
    qualified_attributes: bool,
}

#[derive(Clone, Copy)]
pub struct Def<'a> {
    pub node: &'a Element,
    pub unit: Unit<'a>,
}

#[derive(Default)]
pub struct Schemas<'a> {
    elements: HashMap<Name, Def<'a>>,
    types: HashMap<Name, Def<'a>>,
    groups: HashMap<Name, Def<'a>>,
    attributes: HashMap<Name, Def<'a>>,
    attribute_groups: HashMap<Name, Def<'a>>,
    /// Which type extends which, in the order read.
    derived: HashMap<Name, Vec<Name>>,
    /// Which element can substitute which.
    substitutes: HashMap<Name, Vec<Name>>,
}

impl<'a> Schemas<'a> {
    /// `namespace` is that of the containing schema when an `include`d file declares none.
    pub fn add(&mut self, schema: &'a Element, namespace: &'a str) {
        let own = schema.value("targetNamespace");
        let unit = Unit {
            namespace: if own.is_empty() { namespace } else { own },
            qualified_elements: schema.value("elementFormDefault") == "qualified",
            qualified_attributes: schema.value("attributeFormDefault") == "qualified",
        };
        let mut declarations: Vec<&Element> = schema.elements().collect();
        // Declarations in `redefine` replace the old ones, so read them last.
        let redefined = schema
            .children_named("redefine")
            .flat_map(Element::elements);
        declarations.extend(redefined);
        for node in declarations {
            self.declare(Def { node, unit });
        }
    }

    fn declare(&mut self, def: Def<'a>) {
        let name = def.node.value("name");
        if name.is_empty() {
            return;
        }
        let key = (def.unit.namespace.to_owned(), name.to_owned());
        let into = match def.node.name.as_str() {
            "element" => {
                let head = def.node.value("substitutionGroup");
                if !head.is_empty() {
                    let head = owned(def.node.resolve(head));
                    self.substitutes.entry(head).or_default().push(key.clone());
                }
                &mut self.elements
            }
            "complexType" | "simpleType" => {
                let base = def.node.descendants().into_iter();
                let base = base
                    .filter(|node| node.name == "extension")
                    .map(|node| node.resolve(node.value("base")))
                    .next();
                if let Some(base) = base {
                    self.derived
                        .entry(owned(base))
                        .or_default()
                        .push(key.clone());
                }
                &mut self.types
            }
            "group" => &mut self.groups,
            "attribute" => &mut self.attributes,
            "attributeGroup" => &mut self.attribute_groups,
            _ => return,
        };
        into.insert(key, def);
    }

    /// Look up a global element.
    pub fn element(&self, name: &Name) -> Option<Def<'a>> {
        lookup(&self.elements, name)
    }

    pub fn type_of(&self, name: &Name) -> Option<Def<'a>> {
        lookup(&self.types, name)
    }

    /// The first non-abstract type that extends `base`.
    fn concrete(&self, base: &Name) -> Option<Name> {
        let is_concrete = |name: &&Name| {
            self.type_of(name)
                .is_some_and(|def| def.node.value("abstract") != "true")
        };
        self.derived.get(base)?.iter().find(is_concrete).cloned()
    }

    /// The first element that can substitute the abstract element `head`.
    fn substitute(&self, head: &Name) -> Option<Def<'a>> {
        let found = self.substitutes.get(head)?.iter();
        let mut found = found.filter_map(|name| self.element(name));
        found.find(|def| def.node.value("abstract") != "true")
    }

    fn group(&self, name: &Name) -> Option<Def<'a>> {
        lookup(&self.groups, name)
    }

    fn attribute(&self, name: &Name) -> Option<Def<'a>> {
        lookup(&self.attributes, name)
    }

    fn attribute_group(&self, name: &Name) -> Option<Def<'a>> {
        lookup(&self.attribute_groups, name)
    }
}

/// Hand-written files often name things without the right namespace, so when only one declaration has that name
/// it is taken to be it.
pub fn lookup<T: Copy>(known: &HashMap<Name, T>, name: &Name) -> Option<T> {
    if let Some(found) = known.get(name) {
        return Some(*found);
    }
    let mut same = known.iter().filter(|((_, local), _)| *local == name.1);
    let (_, only) = same.next()?;
    same.next().is_none().then_some(*only)
}

pub fn owned((space, name): (std::sync::Arc<str>, String)) -> Name {
    (space.to_string(), name)
}
