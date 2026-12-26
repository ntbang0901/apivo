//! Những giá trị mà người viết đặc tả đã cho sẵn.

use serde_json::Value as Json;

use super::Sampler;
use crate::{
    read::{Node, Value},
    schema::{Shape, Type},
};

impl<'a> Sampler<'_, 'a> {
    /// Ví dụ, giá trị mặc định hay giá trị đầu tiên trong danh sách mà người viết đặc tả đã cho.
    pub fn authored(&self, node: &'a Node) -> Option<Json> {
        self.given(&self.schemas.shape(&[node]), &[node])
    }

    /// Ví dụ như người viết muốn nói, và nó có hợp với schema không.
    pub fn written(&self, example: &Node, schema: Option<&'a Node>) -> (Json, bool) {
        let nodes: Vec<&Node> = schema.into_iter().collect();
        let types = self.schemas.shape(&nodes).types();
        let mut value = meant(example, &types);
        // JSON viết sẵn trong một chuỗi, khi schema không nói đó là chuỗi.
        if let Json::String(text) = &value
            && text.trim_start().starts_with(['{', '['])
            && !types.contains(&Type::String)
            && let Ok(inside) = serde_json::from_str(text)
        {
            value = inside;
        }
        let value = self.without_hidden(value, &nodes);
        let is_valid = self.schemas.is_valid(&value, &nodes, self.side);
        (value, is_valid)
    }

    pub(super) fn given(&self, shape: &Shape<'a>, nodes: &[&'a Node]) -> Option<Json> {
        let types = shape.types();
        let constant = shape.find("const").map(|node| meant(node, &types));
        if self.names_types {
            return constant;
        }
        let examples = shape.parts.iter().flat_map(|part| {
            let many = part.get("examples").map(Node::list).unwrap_or_default();
            let one = part.get("example").or_else(|| part.get("x-example"));
            one.into_iter().chain(many)
        });
        let defaults = shape.all("default").filter(|node| !is_blank(node));
        let written = examples.chain(defaults).map(|node| meant(node, &types));
        // Trong mảng không được trùng thì mọi phần tử đều lấy cùng một ví dụ là sai.
        let written = written.filter(|_| self.turn == 0);
        let choices = shape.find("enum").map(Node::list).unwrap_or_default();
        let turn = self.turn.checked_rem(choices.len()).unwrap_or(0);
        let choices = choices[turn..].iter().chain(&choices[..turn]);
        let choices = choices
            .filter(|node| !matches!(node.value, Value::Null))
            .map(|node| meant(node, &types));
        constant
            .into_iter()
            .chain(written)
            .chain(choices)
            .map(|value| self.without_hidden(value, nodes))
            .find(|value| self.schemas.is_valid(value, nodes, self.side))
    }

    /// Ví dụ của cả object hay kèm những trường chỉ server mới được trả về.
    fn without_hidden(&self, value: Json, nodes: &[&'a Node]) -> Json {
        if !matches!(value, Json::Object(_) | Json::Array(_)) {
            return value;
        }
        let shape = self.schemas.shape(nodes);
        match value {
            Json::Object(map) => {
                let properties = shape.properties();
                let kept = map.into_iter().filter_map(|(name, value)| {
                    match properties.iter().find(|(known, _)| *known == name) {
                        Some((_, nodes)) if self.schemas.is_hidden(nodes, self.side) => None,
                        Some((_, nodes)) => {
                            let value = self.without_hidden(value, nodes);
                            Some((name, value))
                        }
                        None => Some((name, value)),
                    }
                });
                Json::Object(kept.collect())
            }
            Json::Array(items) => {
                let schema: Vec<&Node> = shape.all("items").collect();
                let clean = |item| self.without_hidden(item, &schema);
                items.into_iter().map(clean).collect()
            }
            value => value,
        }
    }
}

/// Giá trị người viết muốn nói: `example: 10` ở trường kiểu chữ là `"10"`, và ngược lại.
fn meant(node: &Node, types: &[Type]) -> Json {
    let has = |kind| types.contains(&kind);
    match &node.value {
        Value::Number(text) if has(Type::String) && !has(Type::Number) && !has(Type::Integer) => {
            Json::String(text.to_string())
        }
        Value::Bool(on) if has(Type::String) && !has(Type::Boolean) => on.to_string().into(),
        Value::Text(text) if !types.is_empty() && !has(Type::String) => {
            serde_json::from_str(text).unwrap_or_else(|_| node.to_json())
        }
        _ => node.to_json(),
    }
}

/// `default: ""` hay `default: []` đúng nhưng không cho người dùng thấy gì.
fn is_blank(node: &Node) -> bool {
    match &node.value {
        Value::Null => true,
        Value::Text(text) => text.is_empty(),
        Value::List(items) => items.is_empty(),
        Value::Map(entries) => entries.is_empty(),
        _ => false,
    }
}
