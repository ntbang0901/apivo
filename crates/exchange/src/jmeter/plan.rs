//! Cây của một test plan: mỗi phần tử đi kèm `hashTree` chứa các con của nó.

use crate::{Unreadable, xml::Element};

pub struct Node<'a> {
    pub element: &'a Element,
    pub children: Vec<Node<'a>>,
}

/// Một số phần tử JMeter viết hai cách: tên lớp đầy đủ, hay chỉ phần cuối.
pub fn kind(element: &Element) -> &str {
    let tag = element.tag.as_str();
    tag.rsplit('.').next().unwrap_or(tag)
}

impl<'a> Node<'a> {
    pub fn kind(&self) -> &'a str {
        kind(self.element)
    }

    pub fn name(&self) -> &'a str {
        self.element.value("testname")
    }

    pub fn is_on(&self) -> bool {
        self.element.value("enabled") != "false"
    }
}

/// Cây bắt đầu từ `TestPlan`. Một mảnh được lưu riêng không có Test Plan thì lấy cả những gì nó có.
pub fn tree(root: &Element) -> Result<Node<'_>, Unreadable> {
    let mut top = root.child("hashTree").map(children).unwrap_or_default();
    if let Some(at) = top.iter().position(|node| node.kind() == "TestPlan") {
        return Ok(top.swap_remove(at));
    }
    if top.is_empty() {
        return Err(Unreadable::new("file này không có phần tử nào của JMeter"));
    }
    Ok(Node {
        element: root,
        children: top,
    })
}

fn children(tree: &Element) -> Vec<Node<'_>> {
    let mut found: Vec<Node> = vec![];
    for element in tree.elements() {
        if element.name == "hashTree" {
            if let Some(last) = found.last_mut() {
                last.children = children(element);
            }
        } else {
            found.push(Node {
                element,
                children: vec![],
            });
        }
    }
    found
}

/// Giá trị của một `…Prop` theo tên, trống khi không có.
pub fn prop(element: &Element, name: &str) -> String {
    let found = element.elements().find(|one| one.value("name") == name);
    match found {
        // `<doubleProp><name>…</name><value>…</value></doubleProp>`
        None => element
            .elements()
            .find(|one| one.child_text("name") == name)
            .map(|one| one.child_text("value"))
            .unwrap_or_default(),
        Some(found) => found.text(),
    }
}

pub fn flag(element: &Element, name: &str) -> bool {
    prop(element, name).trim() == "true"
}

/// Các mục của một `collectionProp`, kể cả khi nó nằm trong `elementProp` tên `owner`.
pub fn items<'a>(element: &'a Element, owner: &str, collection: &str) -> Vec<&'a Element> {
    let holder = match owner {
        "" => Some(element),
        owner => element.elements().find(|one| one.value("name") == owner),
    };
    holder
        .and_then(|holder| {
            holder
                .elements()
                .find(|one| one.value("name") == collection)
        })
        .map(|list| list.elements().collect())
        .unwrap_or_default()
}
