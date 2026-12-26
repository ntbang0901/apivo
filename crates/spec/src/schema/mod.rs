//! JSON Schema như đặc tả API dùng: gộp các phần của nó, kiểm một giá trị, và dựng giá trị mẫu.

mod check;
mod pattern;
mod sample;
mod strings;
#[cfg(test)]
mod tests;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use serde_json::Value as Json;

use crate::{
    files::Issue,
    read::{Node, Value},
    refs::{Refs, reference},
};
use pattern::Pattern;
pub use sample::Sampler;

/// Giá trị đi theo chiều nào, vì có trường chỉ server mới được trả về hay chỉ client mới được gửi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Request,
    Response,
}

impl Side {
    /// Trường này không có mặt ở chiều này.
    fn hides(self, node: &Node) -> bool {
        node.is_on(match self {
            Self::Request => "readOnly",
            Self::Response => "writeOnly",
        })
    }
}

/// Mọi schema của một đặc tả. Mỗi schema là một `Node` trong file, không có bản sao nào.
pub struct Schemas<'a> {
    pub refs: Refs<'a>,
    patterns: RefCell<HashMap<&'a str, Option<Rc<Pattern>>>>,
    issues: RefCell<Vec<Issue>>,
    /// Số bước của lần kiểm đang chạy.
    steps: Cell<usize>,
    /// Schema đang kiểm dở và giá trị mà nó đang kiểm.
    checking: RefCell<Vec<(*const Node, *const Json)>>,
}

/// Các điều kiện cùng áp lên một giá trị, sau khi đã đi theo `$ref` và mở `allOf`.
#[derive(Clone, Default)]
pub struct Shape<'a> {
    pub parts: Vec<&'a Node>,
    /// Tên của schema đầu tiên được nhắc tới bằng `$ref`.
    pub name: Option<&'a str>,
    /// Các schema đã đi qua, để biết khi nào quay lại chỗ cũ.
    through: Vec<*const Node>,
    groups: Vec<Group<'a>>,
}

/// Một `oneOf` hay `anyOf`.
#[derive(Clone, Copy)]
struct Group<'a> {
    branches: &'a [Node],
    owner: &'a Node,
}

const DEEPEST_NESTING: usize = 64;

impl<'a> Schemas<'a> {
    pub fn new(refs: Refs<'a>) -> Self {
        Self {
            refs,
            patterns: RefCell::default(),
            issues: RefCell::default(),
            steps: Cell::default(),
            checking: RefCell::default(),
        }
    }

    pub fn shape(&self, nodes: &[&'a Node]) -> Shape<'a> {
        let mut shape = Shape::default();
        for node in nodes {
            self.gather(node, &mut shape, 0);
        }
        shape
    }

    /// Hình dạng của một giá trị đã có: mỗi `oneOf` hay `anyOf` đi theo nhánh mà giá trị đó khớp.
    pub fn shape_of(&self, value: &Json, nodes: &[&'a Node], side: Side) -> Shape<'a> {
        let mut shape = self.shape(nodes);
        for _ in 0..DEEPEST_NESTING {
            let Some(group) = shape.groups.pop() else {
                break;
            };
            let mut branches = group.branches.iter();
            let fits = |branch: &&'a Node| self.is_valid(value, &[branch], side);
            if let Some(branch) = branches.find(fits).or(group.branches.first()) {
                let name = reference(branch).map(last_name);
                self.gather(branch, &mut shape, 0);
                shape.name = name.or(shape.name);
            }
        }
        shape
    }

    /// Người viết đặc tả đã cho sẵn một giá trị.
    pub fn authors(&self, node: &'a Node) -> bool {
        let shape = self.shape(&[node]);
        let keys = [
            "example",
            "examples",
            "x-example",
            "default",
            "const",
            "enum",
        ];
        keys.iter().any(|key| shape.find(key).is_some())
    }

    /// Nội dung là byte chứ không phải chữ.
    pub fn is_file(&self, node: &'a Node) -> bool {
        let shape = self.shape(&[node]);
        let is = |key: &str, value: &str| shape.all(key).any(|one| one.plain() == Some(value));
        // OpenAPI 3.1 nói một phần là file bằng cách ghi kiểu nội dung mà không ghi cách mã hóa.
        let media = shape.find("contentMediaType").and_then(Node::text);
        let is_media =
            media.is_some_and(|media| !media.contains("json") && !media.starts_with("text/"));
        is("type", "file")
            || is("format", "binary")
            || is("contentEncoding", "binary")
            || is_media && shape.find("contentEncoding").is_none()
    }

    /// Những `$ref` hỏng gặp phải từ lần hỏi trước.
    pub fn take_issues(&self) -> Vec<Issue> {
        self.issues.take()
    }

    fn gather(&self, node: &'a Node, shape: &mut Shape<'a>, depth: usize) {
        if depth > DEEPEST_NESTING {
            return;
        }
        if let Some(name) = reference(node) {
            match self.refs.target(node.at.file, name) {
                Ok(target) if shape.through.contains(&std::ptr::from_ref(target)) => {}
                Ok(target) => {
                    shape.name.get_or_insert(last_name(name));
                    shape.through.push(target);
                    self.gather(target, shape, depth + 1);
                }
                Err(reason) => self.report(Issue::new(node.at, reason)),
            }
        }
        shape.parts.push(node);
        for part in node.get("allOf").map(Node::list).unwrap_or_default() {
            self.gather(part, shape, depth + 1);
        }
        for key in ["oneOf", "anyOf"] {
            let branches = node.get(key).map(Node::list).unwrap_or_default();
            if !branches.is_empty() {
                shape.groups.push(Group {
                    branches,
                    owner: node,
                });
            }
        }
    }

    fn report(&self, issue: Issue) {
        let mut issues = self.issues.borrow_mut();
        if !issues.contains(&issue) {
            issues.push(issue);
        }
    }

    /// `None` khi mẫu dùng cú pháp mà app chưa hiểu.
    fn pattern(&self, text: &'a str) -> Option<Rc<Pattern>> {
        let mut known = self.patterns.borrow_mut();
        let read = || Pattern::parse(text).map(Rc::new);
        known.entry(text).or_insert_with(read).clone()
    }
}

impl<'a> Shape<'a> {
    /// Giá trị đầu tiên của một khóa trong các phần.
    pub fn find(&self, key: &str) -> Option<&'a Node> {
        self.parts.iter().find_map(|part| part.get(key))
    }

    pub fn all(&self, key: &str) -> impl Iterator<Item = &'a Node> {
        self.parts.iter().filter_map(move |part| part.get(key))
    }

    /// Các kiểu được phép. Trống là kiểu gì cũng được.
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

    /// Kiểu để dựng giá trị mẫu, đoán theo các khóa khác khi không ghi rõ.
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

    /// Các trường khai trong mọi phần, theo thứ tự gặp, kèm mọi schema nói về trường đó.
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
    /// Nhận cả những tên sai chuẩn mà ý vẫn rõ.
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

/// Các kiểu ghi ngay ở phần này, kể cả `nullable` của OpenAPI 3.0.
fn own_types(node: &Node) -> Vec<Type> {
    // Trước OpenAPI 3.1, mọi thứ đứng cạnh `$ref` đều bị bỏ qua, nên có đặc tả ghi `type` sai ở đó.
    if reference(node).is_some() {
        return vec![];
    }
    let mut types: Vec<Type> = vec![];
    for name in node.strings("type") {
        match Type::parse(name) {
            Some(one) => types.push(one),
            // Tên lạ thì không biết gì để mà giới hạn.
            None => return vec![],
        }
    }
    let may_be_null = node.is_on("nullable") || node.is_on("x-nullable");
    if may_be_null && !types.is_empty() && !types.contains(&Type::Null) {
        types.push(Type::Null);
    }
    types
}

/// Schema `false` không nhận giá trị nào.
fn is_never(node: &Node) -> bool {
    matches!(node.value, Value::Bool(false))
}

pub fn last_name(reference: &str) -> &str {
    let last = reference.rsplit(['/', '#']).next().unwrap_or(reference);
    if last.is_empty() { reference } else { last }
}
