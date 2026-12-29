//! A `complexType` after merging inheritance: attributes, child elements, or text.

use s1post_exchange::xml::Element;

use super::{Def, Name, SOAP_ENCODING, Schemas, XSD, owned};

const DEEPEST: usize = 32;
/// A type or attribute group reached twice at every level would otherwise be read billions of times.
const MOST_STEPS: usize = 2_000;

#[derive(Default)]
pub(super) struct Content<'a> {
    pub attributes: Vec<Attribute>,
    /// The `sequence`, `choice`, `all` and `group` blocks, those of the base type first.
    pub particles: Vec<Def<'a>>,
    /// Set when the element only holds text.
    pub text: Option<String>,
    /// Element type of an array written in SOAP encoding.
    pub array_of: Option<Name>,
    steps: usize,
}

pub(super) struct Attribute {
    /// Namespace, empty when the attribute needs no prefix.
    pub space: String,
    pub name: String,
    pub value: String,
    pub is_required: bool,
}

impl<'a> Schemas<'a> {
    pub(super) fn content(&self, complex: Def<'a>) -> Content<'a> {
        let mut content = Content::default();
        self.gather(complex, &mut content, 0);
        content
    }

    fn gather(&self, complex: Def<'a>, content: &mut Content<'a>, depth: usize) {
        content.steps += 1;
        if depth > DEEPEST || content.steps > MOST_STEPS {
            return;
        }
        let Def { node, unit } = complex;
        for child in node.elements() {
            let def = Def { node: child, unit };
            match child.name.as_str() {
                "sequence" | "choice" | "all" | "group" => content.particles.push(def),
                "attribute" => self.attribute_of(def, content),
                "attributeGroup" => self.group_of(def, content, depth),
                "simpleContent" => self.simple_content(def, content, depth),
                "complexContent" => {
                    for step in child.elements() {
                        let def = Def { node: step, unit };
                        let base = owned(step.resolve(step.value("base")));
                        match step.name.as_str() {
                            "extension" => {
                                if let Some(base) = self.type_of(&base) {
                                    self.gather(base, content, depth + 1);
                                }
                                self.gather(def, content, depth + 1);
                            }
                            // `restriction` redeclares all the child elements.
                            "restriction" if base == (SOAP_ENCODING.into(), "Array".into()) => {
                                content.array_of = array_type(step);
                                if content.array_of.is_none() {
                                    self.gather(def, content, depth + 1);
                                }
                            }
                            "restriction" => self.gather(def, content, depth + 1),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn simple_content(&self, outer: Def<'a>, content: &mut Content<'a>, depth: usize) {
        let unit = outer.unit;
        for step in outer.node.elements() {
            let base = owned(step.resolve(step.value("base")));
            match self.type_of(&base).filter(|_| base.0 != XSD) {
                Some(base) if base.node.name == "complexType" => {
                    self.gather(base, content, depth + 1);
                }
                Some(base) => content.text = Some(self.value_of(base.node)),
                None => content.text = Some(self.named_value(&base.0, &base.1)),
            }
            // Further limits at this step narrow the values of the base type.
            if step.name == "restriction" && step.child("enumeration").is_some() {
                content.text = step
                    .child("enumeration")
                    .map(|one| one.value("value").to_owned());
            }
            self.gather(Def { node: step, unit }, content, depth + 1);
        }
    }

    fn group_of(&self, reference: Def<'a>, content: &mut Content<'a>, depth: usize) {
        let name = owned(reference.node.resolve(reference.node.value("ref")));
        if let Some(group) = self.attribute_group(&name) {
            self.gather(group, content, depth + 1);
        }
    }

    fn attribute_of(&self, declared: Def<'a>, content: &mut Content<'a>) {
        let Def { node, unit } = declared;
        if node.value("use") == "prohibited" {
            return;
        }
        let is_required = node.value("use") == "required";
        let reference = node.value("ref");
        let (space, found) = if reference.is_empty() {
            let is_qualified = match node.value("form") {
                "" => unit.qualified_attributes,
                form => form == "qualified",
            };
            let space = if is_qualified { unit.namespace } else { "" };
            (space.to_owned(), declared)
        } else {
            let name = owned(node.resolve(reference));
            match self.attribute(&name) {
                Some(found) => (name.0, found),
                None => return,
            }
        };
        let name = found.node.value("name");
        if name.is_empty() {
            return;
        }
        let written = [node, found.node]
            .iter()
            .find_map(|one| one.attribute("fixed").or_else(|| one.attribute("default")))
            .map(str::to_owned);
        let value = written.unwrap_or_else(|| match found.node.value("type") {
            "" => found
                .node
                .child("simpleType")
                .map_or_else(|| "string".into(), |one| self.value_of(one)),
            kind => {
                let (space, name) = owned(found.node.resolve(kind));
                self.named_value(&space, &name)
            }
        });
        content.attributes.retain(|one| one.name != name);
        content.attributes.push(Attribute {
            space,
            name: name.to_owned(),
            value,
            is_required,
        });
    }
}

/// `wsdl:arrayType="tns:Item[]"` written on the `soapenc:arrayType` attribute.
fn array_type(restriction: &Element) -> Option<Name> {
    let attribute = restriction.children_named("attribute").find_map(|one| {
        let found = one.attribute_in("http://schemas.xmlsoap.org/wsdl/", "arrayType")?;
        Some((one, found))
    })?;
    let (node, kind) = attribute;
    Some(owned(node.resolve(kind.split('[').next()?)))
}
