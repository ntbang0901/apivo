use std::sync::Arc;

/// Không gian tên gắn với tiền tố `xml:`, lúc nào cũng có sẵn.
pub(super) const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// Các tiền tố đang dùng được tại một phần tử.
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
    /// Tên như viết trong file, gồm cả tiền tố.
    pub tag: String,
    /// Tên không kèm tiền tố.
    pub name: String,
    /// Trống khi phần tử không thuộc không gian tên nào.
    pub namespace: Arc<str>,
    pub(super) attributes: Vec<Attribute>,
    pub children: Vec<Node>,
    /// Chỗ bắt đầu thẻ mở, tính bằng byte trong chữ đã giải mã.
    pub at: usize,
    /// Chỗ ngay sau thẻ mở.
    pub tag_end: usize,
    /// Đoạn chữ nằm giữa thẻ mở và thẻ đóng, `None` với thẻ tự đóng.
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
    /// Thuộc tính viết đúng tên này, gồm cả tiền tố nếu có.
    pub fn attribute(&self, tag: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|one| one.tag == tag);
        found.map(|one| one.value.as_str())
    }

    /// Thuộc tính mang tên này ở một không gian tên, tiền tố là gì cũng được.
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

    /// Giá trị của thuộc tính, trống khi không có.
    pub fn value(&self, tag: &str) -> &str {
        self.attribute(tag).unwrap_or_default()
    }

    /// Mọi thuộc tính, trừ những khai báo không gian tên.
    pub fn attributes(&self) -> impl Iterator<Item = (&str, &str)> {
        let real = self
            .attributes
            .iter()
            .filter(|one| one.tag != "xmlns" && !one.tag.starts_with("xmlns:"));
        real.map(|one| (one.tag.as_str(), one.value.as_str()))
    }

    /// Tiền tố và không gian tên khai ngay tại phần tử này.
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

    /// Phần tử con đầu tiên mang tên này, bỏ qua tiền tố.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|one| one.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.elements().filter(move |one| one.name == name)
    }

    /// Chữ nằm trong phần tử, gồm cả chữ của phần tử con.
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

    /// Chữ của phần tử con đầu tiên mang tên này, trống khi không có.
    pub fn child_text(&self, name: &str) -> String {
        self.child(name).map(Element::text).unwrap_or_default()
    }

    /// Đổi một tên kiểu `tns:Order` viết trong thuộc tính thành không gian tên và tên.
    pub fn resolve(&self, qualified: &str) -> (Arc<str>, String) {
        let qualified = qualified.trim();
        let (prefix, name) = qualified.split_once(':').unwrap_or(("", qualified));
        let space = self.scope.find(prefix).cloned().unwrap_or_default();
        (space, name.to_owned())
    }

    /// Tiền tố đang gắn với một không gian tên tại đây.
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

    /// Mọi phần tử bên trong, sâu tới đâu cũng được, theo thứ tự trong file.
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
