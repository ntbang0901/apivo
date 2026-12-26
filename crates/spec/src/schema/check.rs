use std::collections::HashSet;

use serde_json::Value as Json;

use super::{Schemas, Side, Type, own_types};
use crate::{
    read::{Node, Value},
    refs::reference,
};

const DEEPEST: usize = 100;
/// Vài schema nhắc lẫn nhau đủ tạo ra hàng tỉ đường đi. Đi tới đây mà chưa thấy sai thì coi là đúng.
const MOST_STEPS: usize = 200_000;

/// Chỗ đầu tiên không khớp với schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// Đường đi tới chỗ đó, ví dụ `["items", "0", "id"]`.
    pub path: Vec<String>,
    /// Từ khóa của schema bị vi phạm.
    pub rule: &'static str,
}

type Checked = Result<(), Mismatch>;

fn broken(rule: &'static str) -> Checked {
    Err(Mismatch { path: vec![], rule })
}

impl<'a> Schemas<'a> {
    /// Kiểm một giá trị theo những từ khóa app hiểu. Từ khóa lạ và `format` không làm giá trị sai.
    pub fn check(&self, value: &Json, node: &'a Node, side: Side) -> Checked {
        self.steps.set(0);
        self.checked(value, node, side, 0)
    }

    pub fn is_valid(&self, value: &Json, nodes: &[&'a Node], side: Side) -> bool {
        nodes
            .iter()
            .all(|node| self.check(value, node, side).is_ok())
    }

    fn checked(&self, value: &Json, node: &'a Node, side: Side, depth: usize) -> Checked {
        self.steps.set(self.steps.get() + 1);
        if depth > DEEPEST || self.steps.get() > MOST_STEPS {
            return Ok(());
        }
        if !node.is_map() {
            return match node.value {
                Value::Bool(false) => broken("false"),
                _ => Ok(()),
            };
        }
        let deeper = |value: &Json, node: &'a Node| self.checked(value, node, side, depth + 1);
        if reference(node).is_some()
            && let Ok(target) = self.refs.follow(node)
        {
            let place = (std::ptr::from_ref(target), std::ptr::from_ref(value));
            // Schema nhắc lại chính nó cho cùng một giá trị thì không nói thêm điều gì.
            if !self.checking.borrow().contains(&place) {
                self.checking.borrow_mut().push(place);
                let found = deeper(value, target);
                self.checking.borrow_mut().pop();
                found?;
            }
        }
        let types = own_types(node);
        if !types.is_empty() && !types.iter().any(|one| is_type(value, *one)) {
            return broken("type");
        }
        // `enum: [1, 2]` ở một trường kiểu chữ là quên dấu nháy.
        let is_loose = types.contains(&Type::String);
        if let Some(values) = node.get("enum")
            && !values.list().is_empty()
            && !is_about_items(&types, values)
            && !values
                .list()
                .iter()
                .any(|one| is_same(value, one, is_loose))
            && !(value.is_null() && types.contains(&Type::Null))
        {
            return broken("enum");
        }
        if let Some(only) = node.get("const")
            && !is_same(value, only, is_loose)
        {
            return broken("const");
        }
        for part in list(node, "allOf") {
            deeper(value, part)?;
        }
        let fitting = |key| {
            let fits = |part: &&'a Node| deeper(value, part).is_ok();
            list(node, key).iter().filter(fits).count()
        };
        if !list(node, "anyOf").is_empty() && fitting("anyOf") == 0 {
            return broken("anyOf");
        }
        if !list(node, "oneOf").is_empty() && fitting("oneOf") != 1 {
            return broken("oneOf");
        }
        if let Some(not) = node.get("not")
            && deeper(value, not).is_ok()
        {
            return broken("not");
        }
        if let Some(condition) = node.get("if") {
            let next = if deeper(value, condition).is_ok() {
                "then"
            } else {
                "else"
            };
            if let Some(next) = node.get(next) {
                deeper(value, next)?;
            }
        }
        match value {
            Json::Number(_) => number(value, node),
            Json::String(text) => self.string(text, node),
            Json::Array(items) => self.array(items, node, side, depth),
            Json::Object(map) => self.object(map, node, side, depth),
            _ => Ok(()),
        }
    }

    fn string(&self, text: &str, node: &'a Node) -> Checked {
        let length = text.chars().count();
        if node.count("minLength").is_some_and(|least| length < least) {
            return broken("minLength");
        }
        if node.count("maxLength").is_some_and(|most| length > most) {
            return broken("maxLength");
        }
        let pattern = node.get("pattern").and_then(Node::text);
        let pattern = pattern.and_then(|text| self.pattern(text));
        if pattern.is_some_and(|pattern| !pattern.matches(text)) {
            return broken("pattern");
        }
        Ok(())
    }

    fn array(&self, items: &[Json], node: &'a Node, side: Side, depth: usize) -> Checked {
        if node
            .count("minItems")
            .is_some_and(|least| items.len() < least)
        {
            return broken("minItems");
        }
        if node
            .count("maxItems")
            .is_some_and(|most| items.len() > most)
        {
            return broken("maxItems");
        }
        if node.is_on("uniqueItems") {
            let mut seen = HashSet::new();
            if !items.iter().all(|item| seen.insert(item.to_string())) {
                return broken("uniqueItems");
            }
        }
        for (index, item) in items.iter().enumerate() {
            if let Some(schema) = item_schema(node, index) {
                self.checked(item, schema, side, depth + 1)
                    .map_err(|error| inside(error, index.to_string()))?;
            }
        }
        if let Some(wanted) = node.get("contains")
            && !items
                .iter()
                .any(|item| self.checked(item, wanted, side, depth + 1).is_ok())
        {
            return broken("contains");
        }
        Ok(())
    }

    fn object(
        &self,
        map: &serde_json::Map<String, Json>,
        node: &'a Node,
        side: Side,
        depth: usize,
    ) -> Checked {
        let properties = node.get("properties");
        let hidden = |name: &str| {
            let schema = properties.and_then(|all| all.get(name));
            schema.is_some_and(|schema| self.is_hidden(&[schema], side))
        };
        for name in list(node, "required").iter().filter_map(Node::plain) {
            if !map.contains_key(name) && !hidden(name) {
                return broken("required").map_err(|error| inside(error, name.to_owned()));
            }
        }
        if node
            .count("minProperties")
            .is_some_and(|least| map.len() < least)
        {
            return broken("minProperties");
        }
        if node
            .count("maxProperties")
            .is_some_and(|most| map.len() > most)
        {
            return broken("maxProperties");
        }
        for (name, value) in map {
            let deeper = |schema: &'a Node| {
                self.checked(value, schema, side, depth + 1)
                    .map_err(|error| inside(error, name.clone()))
            };
            let mut is_declared = false;
            if let Some(schema) = properties.and_then(|all| all.get(name)) {
                is_declared = true;
                deeper(schema)?;
            }
            for (pattern, schema) in entries(node, "patternProperties") {
                if self.pattern(pattern).is_some_and(|one| one.matches(name)) {
                    is_declared = true;
                    deeper(schema)?;
                }
            }
            if !is_declared && let Some(schema) = node.get("additionalProperties") {
                if matches!(schema.value, Value::Bool(false)) {
                    return Err(inside(
                        Mismatch {
                            path: vec![],
                            rule: "additionalProperties",
                        },
                        name.clone(),
                    ));
                }
                deeper(schema)?;
            }
            if let Some(schema) = node.get("propertyNames") {
                self.checked(&Json::String(name.clone()), schema, side, depth + 1)?;
            }
        }
        for (name, needed) in entries(node, "dependentRequired") {
            let is_missing = |one: &Node| one.plain().is_some_and(|one| !map.contains_key(one));
            if map.contains_key(&**name) && needed.list().iter().any(is_missing) {
                return broken("dependentRequired");
            }
        }
        Ok(())
    }

    /// Trường chỉ dành cho chiều ngược lại, kể cả khi điều đó ghi ở schema được nhắc tới.
    pub fn is_hidden(&self, nodes: &[&'a Node], side: Side) -> bool {
        let hides = |node: &&'a Node| {
            side.hides(node)
                || reference(node).is_some()
                    && self.refs.follow(node).is_ok_and(|node| side.hides(node))
        };
        nodes.iter().any(hides)
    }
}

fn inside(mut error: Mismatch, step: String) -> Mismatch {
    error.path.insert(0, step);
    error
}

fn list<'a>(node: &'a Node, key: &str) -> &'a [Node] {
    node.get(key).map(Node::list).unwrap_or_default()
}

fn entries<'a>(node: &'a Node, key: &str) -> &'a [(Box<str>, Node)] {
    node.get(key).map(Node::entries).unwrap_or_default()
}

/// Schema của phần tử thứ `index`, theo cả cách ghi mới lẫn cách ghi cũ (`items` là danh sách).
pub(super) fn item_schema(node: &Node, index: usize) -> Option<&Node> {
    let items = node.get("items");
    let places = node.get("prefixItems").or(items).map(Node::list);
    if let Some(schema) = places.and_then(|places| places.get(index)) {
        return Some(schema);
    }
    let rest = items.filter(|items| items.list().is_empty());
    rest.or_else(|| node.get("additionalItems"))
}

/// Các giá trị được nhận của từng phần tử mà lại ghi nhầm ở mảng.
fn is_about_items(types: &[Type], values: &Node) -> bool {
    let is_list = |one: &Node| matches!(one.value, Value::List(_) | Value::Null);
    types.contains(&Type::Array) && !values.list().iter().any(is_list)
}

fn is_type(value: &Json, kind: Type) -> bool {
    match kind {
        Type::Null => value.is_null(),
        Type::Boolean => value.is_boolean(),
        Type::Integer => {
            value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|one| one.fract() == 0.0)
        }
        Type::Number => value.is_number(),
        Type::String => value.is_string(),
        Type::Array => value.is_array(),
        Type::Object => value.is_object(),
    }
}

fn is_same(value: &Json, node: &Node, is_loose: bool) -> bool {
    match (value, &node.value) {
        (Json::Number(a), Value::Number(b)) => {
            a.to_string() == **b || a.as_f64() == b.parse::<f64>().ok()
        }
        (Json::String(text), Value::Number(_) | Value::Bool(_)) if is_loose => {
            node.plain() == Some(text)
        }
        (Json::Array(items), Value::List(nodes)) => {
            items.len() == nodes.len()
                && items
                    .iter()
                    .zip(nodes)
                    .all(|(item, node)| is_same(item, node, false))
        }
        (Json::Object(map), Value::Map(entries)) => {
            map.len() == entries.len()
                && map.iter().all(|(key, value)| {
                    node.get(key)
                        .is_some_and(|node| is_same(value, node, false))
                })
        }
        (Json::Number(_) | Json::Array(_) | Json::Object(_), _) => false,
        (value, _) => *value == node.to_json(),
    }
}

/// So số nguyên lớn không qua số thực, vì số thực chỉ đúng tới 2^53.
fn compare(value: &Json, limit: &Node) -> Option<std::cmp::Ordering> {
    let limit = limit.plain()?;
    let whole = |value: &Json| {
        let signed = value.as_i64().map(i128::from);
        signed.or_else(|| value.as_u64().map(i128::from))
    };
    match (whole(value), limit.parse::<i128>()) {
        (Some(value), Ok(limit)) => Some(value.cmp(&limit)),
        _ => value.as_f64()?.partial_cmp(&limit.parse().ok()?),
    }
}

fn number(value: &Json, node: &Node) -> Checked {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let against = |key: &str| node.get(key).and_then(|limit| compare(value, limit));
    let rules = [
        ("minimum", "exclusiveMinimum", Less),
        ("maximum", "exclusiveMaximum", Greater),
    ];
    for (closed, open, wrong) in rules {
        let order = against(closed);
        // OpenAPI 3.0 ghi `exclusiveMinimum: true` cạnh `minimum`, từ 3.1 nó là chính con số.
        if order == Some(wrong) || (order == Some(Equal) && node.is_on(open)) {
            return broken(closed);
        }
        if against(open).is_some_and(|order| order == wrong || order == Equal) {
            return broken(open);
        }
    }
    if let (Some(step), Some(value)) = (node.number("multipleOf"), value.as_f64())
        && step > 0.0
    {
        let times = value / step;
        if (times - times.round()).abs() > 1e-9 * times.abs().max(1.0) {
            return broken("multipleOf");
        }
    }
    Ok(())
}
