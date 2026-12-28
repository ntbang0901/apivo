use std::sync::Arc;

/// The namespace bound to the `xml:` prefix, always available.
pub(super) const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// Prefixes in effect at an element.
#[derive(Debug, Default)]
pub(super) struct Scope {
    pub own: Vec<(String, Arc<str>)>,
    pub outer: Option<Arc<Scope>>,
}

impl Scope {
    pub fn find(&self, prefix: &str) -> Option<&Arc<str>> {
        let own = self.own.iter().rev().find(|(known, _)| known == prefix);
        match own {
            Some((_, space)) => Some(space),
            None => self.outer.as_ref()?.find(prefix),
        }
    }
}

#[derive(Debug)]
pub struct Element {
    /// The name as written in the file, prefix included.
    pub tag: String,
    /// The name without its prefix.
    pub name: String,
    /// Empty when the element is in no namespace.
    pub namespace: Arc<str>,
    pub(super) attributes: Vec<Attribute>,
    pub children: Vec<Node>,
    /// Start of the opening tag, in bytes of the decoded text.
    pub at: usize,
    /// Right after the opening tag.
    pub tag_end: usize,
    /// Text between the opening and closing tags, `None` for a self-closing tag.
    pub inside: Option<(usize, usize)>,
    pub(super) scope: Arc<Scope>,
}

#[derive(Debug)]
pub(super) struct Attribute {
    pub tag: String,
    pub value: String,
}

#[derive(Debug)]
pub enum Node {
    Element(Element),
    Text(String),
}

impl Element {
    /// The attribute written with exactly this name, prefix included.
    pub fn attribute(&self, tag: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|one| one.tag == tag);
        found.map(|one| one.value.as_str())
    }

    /// The attribute of this name in a namespace, whatever the prefix.
    pub fn attribute_in(&self, namespace: &str, name: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|one| {
            one.tag.split_once(':').is_some_and(|(prefix, local)| {
                local == name
                    && self
                        .scope
                        .find(prefix)
                        .is_some_and(|space| &**space == namespace)
            })
        });
        found.map(|one| one.value.as_str())
    }

    /// The attribute value, empty when absent.
    pub fn value(&self, tag: &str) -> &str {
        self.attribute(tag).unwrap_or_default()
    }

    /// Every attribute except namespace declarations.
    pub fn attributes(&self) -> impl Iterator<Item = (&str, &str)> {
        let real = self
            .attributes
            .iter()
            .filter(|one| one.tag != "xmlns" && !one.tag.starts_with("xmlns:"));
        real.map(|one| (one.tag.as_str(), one.value.as_str()))
    }

    /// Prefixes and namespaces declared on this element.
    pub fn namespaces(&self) -> impl Iterator<Item = (&str, &str)> {
        self.attributes.iter().filter_map(|one| {
            let prefix = one.tag.strip_prefix("xmlns:")?;
            Some((prefix, one.value.as_str()))
        })
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|child| match child {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    /// The first child with this name, ignoring prefixes.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|one| one.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.elements().filter(move |one| one.name == name)
    }

    /// Text inside the element, descendants included.
    pub fn text(&self) -> String {
        let mut text = String::new();
        self.collect_text(&mut text);
        text
    }

    fn collect_text(&self, into: &mut String) {
        for child in &self.children {
            match child {
                Node::Text(text) => into.push_str(text),
                Node::Element(element) => element.collect_text(into),
            }
        }
    }

    /// Text of the first child with this name, empty when absent.
    pub fn child_text(&self, name: &str) -> String {
        self.child(name).map(Element::text).unwrap_or_default()
    }

    /// Resolve a name like `tns:Order` written in an attribute into namespace and name.
    pub fn resolve(&self, qualified: &str) -> (Arc<str>, String) {
        let qualified = qualified.trim();
        let (prefix, name) = qualified.split_once(':').unwrap_or(("", qualified));
        let space = self.scope.find(prefix).cloned().unwrap_or_default();
        (space, name.to_owned())
    }

    /// The prefix bound to a namespace here.
    pub fn prefix_of(&self, namespace: &str) -> Option<&str> {
        let mut scope = Some(&self.scope);
        while let Some(one) = scope {
            let found = one.own.iter().find(|(_, space)| &**space == namespace);
            if let Some((prefix, _)) = found {
                return Some(prefix);
            }
            scope = one.outer.as_ref();
        }
        None
    }

    /// Every descendant, at any depth, in file order.
    pub fn descendants(&self) -> Vec<&Element> {
        let mut found = vec![];
        let mut waiting: Vec<&Element> = self.elements().collect();
        waiting.reverse();
        while let Some(element) = waiting.pop() {
            found.push(element);
            let before = waiting.len();
            waiting.extend(element.elements());
            waiting[before..].reverse();
        }
        found
    }
}
