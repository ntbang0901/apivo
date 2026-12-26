//! Dựng XML mẫu theo schema: đúng thứ tự, đúng không gian tên, kèm lời chú ngắn cho chỗ tùy chọn.

use quick_xml::escape::escape;

use super::{Def, Name, SOAP_ENCODING, Schemas, XSD, XSI, content::Content, owned};

/// Kiểu tự chứa chính nó được viết ra chừng này lớp.
const SAME_TYPE: usize = 2;
const DEEPEST: usize = 32;
/// Schema của hệ thống lớn sinh ra mẫu dài vô tận; chừng này là đủ để sửa tay.
const MOST_ELEMENTS: usize = 1500;
const MOST_COPIES: u32 = 3;

/// Phần tử cần viết: một phần tử toàn cục của schema, hoặc một tên thẻ mang một kiểu.
pub enum Shape {
    Element(Name),
    Typed { tag: String, kind: Name },
}

/// Tiền tố của mọi không gian tên đã dùng, để khai một lần ở thẻ ngoài cùng.
#[derive(Default)]
pub struct Prefixes {
    used: Vec<(String, String)>,
    wanted: Vec<(String, String)>,
}

impl Prefixes {
    /// Tiền tố muốn dùng cho một không gian tên, thường là cái WSDL đang dùng.
    pub fn prefer(&mut self, namespace: &str, prefix: &str) {
        let is_reserved =
            ["soapenv", "soapenc", "xsi", "xsd", "xml", "xmlns", ""].contains(&prefix);
        if !is_reserved && !namespace.is_empty() {
            self.wanted.push((namespace.to_owned(), prefix.to_owned()));
        }
    }

    pub fn of(&mut self, namespace: &str) -> String {
        match namespace {
            "" => return String::new(),
            XSI => return self.keep(XSI, "xsi"),
            XSD => return self.keep(XSD, "xsd"),
            SOAP_ENCODING => return self.keep(SOAP_ENCODING, "soapenc"),
            _ => {}
        }
        if let Some((_, prefix)) = self.used.iter().find(|(known, _)| known == namespace) {
            return prefix.clone();
        }
        let wanted = self.wanted.iter().find(|(known, _)| known == namespace);
        let is_free = |prefix: &String| self.used.iter().all(|(_, used)| used != prefix);
        let prefix = wanted
            .map(|(_, prefix)| prefix.clone())
            .filter(is_free)
            .or_else(|| (1..).map(|number| format!("ns{number}")).find(is_free))
            .unwrap_or_default();
        self.keep(namespace, &prefix)
    }

    fn keep(&mut self, namespace: &str, prefix: &str) -> String {
        if self.used.iter().all(|(known, _)| known != namespace) {
            self.used.push((namespace.to_owned(), prefix.to_owned()));
        }
        prefix.to_owned()
    }

    /// Các thuộc tính `xmlns:…`, theo thứ tự dùng tới.
    pub fn declarations(&self) -> String {
        let one =
            |(space, prefix): &(String, String)| format!(" xmlns:{prefix}=\"{}\"", escape(space));
        self.used.iter().map(one).collect()
    }

    pub fn qualified(&mut self, namespace: &str, name: &str) -> String {
        match self.of(namespace).as_str() {
            "" => name.to_owned(),
            prefix => format!("{prefix}:{name}"),
        }
    }
}

pub struct Sampler<'s, 'a> {
    schemas: &'s Schemas<'a>,
    pub prefixes: Prefixes,
    /// Có viết cả những phần tử và thuộc tính không bắt buộc không.
    fill_optional: bool,
    /// SOAP encoding đòi mọi phần tử ghi kiểu của nó.
    pub encoded: bool,
    out: String,
    depth: usize,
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
            open_types: vec![],
            count: 0,
        }
    }

    /// Chữ đã viết, lùi vào `depth` cấp kể từ đây.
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
                    self.comment("Schema không khai phần tử này");
                    self.line(&format!("<{tag}/>"));
                }
            },
            Shape::Typed { tag, kind } => self.typed(tag, kind, ""),
        }
    }

    /// Viết phần tử theo một khai báo `<element>`.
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
        // Kiểu trừu tượng không dùng được trực tiếp, nên chọn một kiểu mở rộng nó và ghi rõ.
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
            self.comment("Kiểu này chứa chính nó, mẫu dừng ở đây");
            return self.line(&format!("<{tag}{attributes}/>"));
        }
        self.open_types.push(kind);
        self.complex(tag, def, attributes);
        self.open_types.pop();
    }

    fn complex(&mut self, tag: &str, def: Def<'a>, mut attributes: String) {
        if self.depth > DEEPEST || self.count >= MOST_ELEMENTS {
            self.comment("Mẫu dừng ở đây cho gọn");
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
        self.open(tag, &(array + &attributes));
        self.typed("item", item, "");
        self.close(tag);
    }

    fn particle(&mut self, def: Def<'a>) {
        if self.count >= MOST_ELEMENTS {
            return;
        }
        let Def { node, unit } = def;
        let (least, most) = occurs(def);
        if most == 0 || (least == 0 && !self.fill_optional) {
            return;
        }
        match node.name.as_str() {
            "element" => self.child_element(def, least, most),
            "sequence" | "all" => {
                self.occurrence(least, most);
                for child in node.elements() {
                    self.particle(Def { node: child, unit });
                }
            }
            "choice" => self.choice(def, least, most),
            "group" => {
                let name = owned(node.resolve(node.value("ref")));
                if let Some(group) = self.schemas.group(&name)
                    && self.depth <= DEEPEST
                {
                    self.occurrence(least, most);
                    // Nhóm có thể nhắc lại chính nó, nên tính như một cấp lùi vào khi đệ quy.
                    self.count += 1;
                    for child in group.node.elements() {
                        self.particle(Def {
                            node: child,
                            unit: group.unit,
                        });
                    }
                }
            }
            "any" => self.comment("Phần tử tùy ý"),
            _ => {}
        }
    }

    fn occurrence(&mut self, least: u32, most: u32) {
        if least == 0 {
            self.comment("Không bắt buộc");
        }
        match most {
            0 | 1 => {}
            u32::MAX => self.comment("Lặp lại được"),
            most => self.comment(&format!("Tối đa {most} lần")),
        }
    }

    fn child_element(&mut self, def: Def<'a>, least: u32, most: u32) {
        let Def { node, unit } = def;
        let reference = node.value("ref");
        let (space, found) = if reference.is_empty() {
            let is_qualified = match node.value("form") {
                "" => unit.qualified_elements,
                form => form == "qualified",
            };
            let space = if is_qualified { unit.namespace } else { "" };
            (space.to_owned(), Some(def))
        } else {
            let name = owned(node.resolve(reference));
            match self.schemas.element(&name) {
                Some(found) if found.node.value("abstract") == "true" => {
                    let substitute = self.schemas.substitute(&name);
                    let space =
                        substitute.map_or_else(String::new, |one| one.unit.namespace.into());
                    (space, substitute.or(Some(found)))
                }
                Some(found) => (found.unit.namespace.to_owned(), Some(found)),
                None => (name.0, None),
            }
        };
        let name = match found {
            Some(found) => found.node.value("name").to_owned(),
            None => owned(node.resolve(reference)).1,
        };
        let tag = self.prefixes.qualified(&space, &name);
        self.occurrence(least, most);
        for _ in 0..least.clamp(1, MOST_COPIES) {
            match found {
                Some(found) => self.declared(&tag, found),
                None => self.line(&format!("<{tag}/>")),
            }
        }
    }

    fn choice(&mut self, def: Def<'a>, least: u32, most: u32) {
        let Def { node, unit } = def;
        let names: Vec<&str> = node
            .children_named("element")
            .map(|one| match one.value("name") {
                "" => one.value("ref").rsplit(':').next().unwrap_or_default(),
                name => name,
            })
            .collect();
        self.occurrence(least, most);
        if names.len() > 1 {
            self.comment(&format!("Chọn một trong: {}", names.join(", ")));
        }
        // Lựa chọn đầu tiên viết ra được gì thì dùng nó.
        for child in node.elements() {
            let before = self.out.len();
            let child = Def { node: child, unit };
            self.particle(child);
            if self.out.len() != before {
                break;
            }
        }
    }
}

fn occurs(def: Def) -> (u32, u32) {
    let number = |key: &str| match def.node.value(key) {
        "unbounded" => Some(u32::MAX),
        text => text.trim().parse().ok(),
    };
    let least = number("minOccurs").unwrap_or(1);
    let most = number("maxOccurs").unwrap_or(1).max(least);
    (
        least,
        if def.node.value("maxOccurs") == "0" {
            0
        } else {
            most
        },
    )
}
