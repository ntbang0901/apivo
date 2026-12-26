use std::collections::HashMap;

use crate::{
    read::{Node, Value},
    refs::reference,
};

/// Các điều kiện cùng áp lên một giá trị, sau khi đã đi theo `$ref` và mở `allOf`.
#[derive(Clone, Default)]
pub struct Shape<'a> {
    pub parts: Vec<&'a Node>,
    /// Tên của schema đầu tiên được nhắc tới bằng `$ref`.
    pub name: Option<&'a str>,
    /// Các schema đã đi qua, để biết khi nào quay lại chỗ cũ.
    pub(super) through: Vec<*const Node>,
    pub(super) groups: Vec<Group<'a>>,
}

/// Một `oneOf` hay `anyOf`.
#[derive(Clone, Copy)]
pub(super) struct Group<'a> {
    pub branches: &'a [Node],
    pub owner: &'a Node,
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
pub(super) fn own_types(node: &Node) -> Vec<Type> {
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
pub(super) fn is_never(node: &Node) -> bool {
    matches!(node.value, Value::Bool(false))
}
