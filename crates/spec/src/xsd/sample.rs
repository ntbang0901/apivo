//! Build sample XML from a schema: right order, right namespaces, with short comments on optional spots.

use quick_xml::escape::escape;

use super::{
    Def, Name, SOAP_ENCODING, Schemas, XSD, XSI, content::Content, owned, prefixes::Prefixes,
};

/// A type that contains itself is written this many levels deep.
const SAME_TYPE: usize = 2;
const DEEPEST: usize = 32;
/// Schemas of large systems give endless samples; this is enough to edit by hand.
const MOST_ELEMENTS: usize = 1500;
const MOST_COPIES: u32 = 3;
/// Model blocks inside one another do not show in `depth`, and a group can lead back to itself.
const DEEPEST_BLOCKS: usize = 300;

mod particle;

/// The element to write: a global element of the schema, or a tag name with a type.
pub enum Shape {
    Element(Name),
    Typed { tag: String, kind: Name },
}

pub struct Sampler<'s, 'a> {
    schemas: &'s Schemas<'a>,
    pub prefixes: Prefixes,
    /// Whether to write the optional elements and attributes too.
    fill_optional: bool,
    /// SOAP encoding requires every element to state its type.
    pub encoded: bool,
    out: String,
    depth: usize,
    blocks: usize,
    open_types: Vec<Name>,
    count: usize,
}

impl<'s, 'a> Sampler<'s, 'a> {
    pub fn new(schemas: &'s Schemas<'a>, fill_optional: bool) -> Self {
        Self {
            schemas,
            prefixes: Prefixes::default(),
            fill_optional,
            encoded: false,
            out: String::new(),
            depth: 0,
            blocks: 0,
            open_types: vec![],
            count: 0,
        }
    }

    /// The text written, indented `depth` levels from here.
    pub fn start(&mut self, depth: usize) {
        self.out.clear();
        self.depth = depth;
        self.count = 0;
    }

    pub fn take(&mut self) -> String {
        std::mem::take(&mut self.out)
    }

    fn line(&mut self, text: &str) {
        for _ in 0..self.depth {
            self.out.push_str("  ");
        }
        self.out.push_str(text);
        self.out.push('\n');
    }

    pub fn comment(&mut self, text: &str) {
        let text = text.replace("--", "- -");
        self.line(&format!("<!--{text}-->"));
    }

    pub fn open(&mut self, tag: &str, attributes: &str) {
        self.line(&format!("<{tag}{attributes}>"));
        self.depth += 1;
    }

    pub fn close(&mut self, tag: &str) {
        self.depth -= 1;
        self.line(&format!("</{tag}>"));
    }

    pub fn leaf(&mut self, tag: &str, attributes: &str, text: &str) {
        self.line(&format!("<{tag}{attributes}>{}</{tag}>", escape(text)));
    }

    pub fn shape(&mut self, shape: &Shape) {
        match shape {
            Shape::Element(name) => match self.schemas.element(name) {
                Some(def) => {
                    let tag = self.prefixes.qualified(def.unit.namespace, &name.1);
                    self.declared(&tag, def);
                }
                None => {
                    let tag = self.prefixes.qualified(&name.0, &name.1);
                    self.comment("The schema does not declare this element");
                    self.line(&format!("<{tag}/>"));
                }
            },
            Shape::Typed { tag, kind } => self.typed(tag, kind, ""),
        }
    }

    /// Write an element from an `<element>` declaration.
    fn declared(&mut self, tag: &str, def: Def<'a>) {
        self.count += 1;
        let Def { node, unit } = def;
        if let Some(fixed) = node
            .attribute("fixed")
            .or_else(|| node.attribute("default"))
        {
            return self.leaf(tag, "", fixed);
        }
        let kind = node.value("type");
        if !kind.is_empty() {
            return self.typed(tag, &owned(node.resolve(kind)), "");
        }
        if let Some(inline) = node.child("complexType") {
            return self.complex(tag, Def { node: inline, unit }, String::new());
        }
        if let Some(inline) = node.child("simpleType") {
            let value = self.schemas.value_of(inline);
            let kind = self.kind_attribute((XSD.into(), "string".into()));
            return self.leaf(tag, &kind, &value);
        }
        let head = node.value("substitutionGroup");
        if !head.is_empty()
            && let Some(head) = self.schemas.element(&owned(node.resolve(head)))
            && !std::ptr::eq(head.node, node)
            && self.count < MOST_ELEMENTS
        {
            return self.declared(tag, head);
        }
        self.leaf(tag, "", "?");
    }

    fn kind_attribute(&mut self, kind: Name) -> String {
        if !self.encoded {
            return String::new();
        }
        let xsi = self.prefixes.of(XSI);
        let name = self.prefixes.qualified(&kind.0, &kind.1);
        format!(" {xsi}:type=\"{name}\"")
    }

    fn typed(&mut self, tag: &str, kind: &Name, attributes: &str) {
        if kind.0 == XSD && kind.1 == "anyType" {
            return self.leaf(tag, attributes, "?");
        }
        let Some(def) = self.schemas.type_of(kind).filter(|_| kind.0 != XSD) else {
            let value = self.schemas.named_value(&kind.0, &kind.1);
            let attributes = self.kind_attribute(kind.clone()) + attributes;
            return self.leaf(tag, &attributes, &value);
        };
        if def.node.name == "simpleType" {
            let value = self.schemas.value_of(def.node);
            let attributes = self.kind_attribute(kind.clone()) + attributes;
            return self.leaf(tag, &attributes, &value);
        }
        // An abstract type cannot be used directly, so pick one that extends it and say which.
        if def.node.value("abstract") == "true"
            && let Some(concrete) = self.schemas.concrete(kind)
        {
            let xsi = self.prefixes.of(XSI);
            let name = self.prefixes.qualified(&concrete.0, &concrete.1);
            let attributes = format!("{attributes} {xsi}:type=\"{name}\"");
            return self.named(tag, concrete, attributes);
        }
        let attributes = self.kind_attribute(kind.clone()) + attributes;
        self.named(tag, kind.clone(), attributes);
    }

    fn named(&mut self, tag: &str, kind: Name, attributes: String) {
        let Some(def) = self.schemas.type_of(&kind) else {
            return self.leaf(tag, &attributes, "?");
        };
        let same = self.open_types.iter().filter(|open| **open == kind).count();
        if same >= SAME_TYPE {
            self.comment("This type contains itself; the sample stops here");
            return self.line(&format!("<{tag}{attributes}/>"));
        }
        self.open_types.push(kind);
        self.complex(tag, def, attributes);
        self.open_types.pop();
    }

    fn complex(&mut self, tag: &str, def: Def<'a>, mut attributes: String) {
        if self.depth > DEEPEST || self.count >= MOST_ELEMENTS {
            self.comment("The sample stops here for brevity");
            return self.line(&format!("<{tag}{attributes}/>"));
        }
        let content = self.schemas.content(def);
        for one in &content.attributes {
            if one.is_required || self.fill_optional {
                let name = self.prefixes.qualified(&one.space, &one.name);
                attributes += &format!(" {name}=\"{}\"", escape(&one.value));
            }
        }
        if let Some(item) = content.array_of {
            return self.array(tag, &item, attributes);
        }
        if let Some(text) = &content.text {
            return self.leaf(tag, &attributes, text);
        }
        self.children(tag, &attributes, &content);
    }

    fn children(&mut self, tag: &str, attributes: &str, content: &Content<'a>) {
        let before = self.out.len();
        self.open(tag, attributes);
        let inside = self.out.len();
        for particle in &content.particles {
            self.particle(*particle);
        }
        if self.out.len() == inside {
            self.depth -= 1;
            self.out.truncate(before);
            return self.line(&format!("<{tag}{attributes}/>"));
        }
        self.close(tag);
    }

    fn array(&mut self, tag: &str, item: &Name, mut attributes: String) {
        let soapenc = self.prefixes.of(SOAP_ENCODING);
        let kind = self.prefixes.qualified(&item.0, &item.1);
        attributes += &format!(" {soapenc}:arrayType=\"{kind}[1]\"");
        let array = self.kind_attribute((SOAP_ENCODING.into(), "Array".into()));
        // Two `xsi:type`s on one tag is broken XML, so drop the type name written from the declaration.
        if !array.is_empty() {
            let typed = format!(" {}:type=\"", self.prefixes.of(XSI));
            if let Some(start) = attributes.find(&typed) {
                let value = start + typed.len();
                let end = attributes[value..]
                    .find('"')
                    .map_or(value, |at| value + at + 1);
                attributes.replace_range(start..end, "");
            }
        }
        self.open(tag, &(array + &attributes));
        self.typed("item", item, "");
        self.close(tag);
    }
}
