//! Dựng một giá trị mẫu hợp lệ. Cùng một schema thì lần nào cũng ra cùng một giá trị.

use serde_json::{Map, Value as Json, json};

use super::{Group, Schemas, Shape, Side, Type, check::item_schema, is_never, last_name};
use crate::{
    files::reference,
    read::{Node, Value},
};

/// Số giá trị trong một mẫu. Đủ để thấy hình dạng, chưa tới mức body dài hàng nghìn dòng.
const ROOM: usize = 300;
/// Quá mức này thì chỉ còn những trường bắt buộc.
const DEEPEST_OPTIONAL: usize = 7;
const DEEPEST: usize = 32;
/// Số lần được dựng thử để chọn nhánh của `oneOf`, cho cả mẫu.
const MOST_TRIES: usize = 400;
/// `minItems` lớn hơn thế này thì mẫu chấp nhận thiếu phần tử.
const MOST_ITEMS: usize = 200;

pub struct Sampler<'s, 'a> {
    schemas: &'s Schemas<'a>,
    side: Side,
    /// Ghi tên kiểu, như `<string>`, thay cho dữ liệu.
    names_types: bool,
    /// Các schema đang dựng dở, để schema nhắc lại chính nó không nở ra mãi.
    open: Vec<*const Node>,
    room: usize,
    tries: usize,
    turn: usize,
    depth: usize,
    /// Giá trị vừa dựng thiếu phần bắt buộc vì schema quay lại chính nó. Trường không bắt buộc nào chứa
    /// nó thì bỏ đi còn hơn.
    is_cut: bool,
}

/// Trường cho biết object thuộc loại nào, và giá trị của nó.
type Tag = (String, String);

impl<'s, 'a> Sampler<'s, 'a> {
    pub fn new(schemas: &'s Schemas<'a>, side: Side, names_types: bool) -> Self {
        Self {
            schemas,
            side,
            names_types,
            open: vec![],
            room: ROOM,
            tries: MOST_TRIES,
            turn: 0,
            depth: 0,
            is_cut: false,
        }
    }

    pub fn sample(&mut self, node: &'a Node) -> Json {
        self.room = ROOM;
        self.tries = MOST_TRIES;
        self.is_cut = false;
        self.value(&[node], true).unwrap_or(Json::Null)
    }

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

    /// `None` là bỏ trống trường này được và nên bỏ. `must` là bằng mọi giá phải có một giá trị.
    fn value(&mut self, nodes: &[&'a Node], must: bool) -> Option<Json> {
        self.room = self.room.saturating_sub(1);
        let shape = self.schemas.shape(nodes);
        let is_open = self.is_open(&shape);
        // Có nhiều nhánh thì còn cơ hội tìm được nhánh không quay lại đây.
        let has_way_out = must && !shape.groups.is_empty();
        if self.depth > DEEPEST || is_open && !has_way_out {
            if !must {
                return None;
            }
            let value = smallest(&shape);
            self.is_cut |= !self.schemas.is_valid(&value, nodes, self.side);
            return Some(value);
        }
        self.depth += 1;
        let was_cut = std::mem::take(&mut self.is_cut);
        let value = self.build(shape, nodes, None);
        self.depth -= 1;
        let is_dropped = self.is_cut && !must;
        self.is_cut = was_cut || self.is_cut && must;
        (!is_dropped).then_some(value)
    }

    fn is_open(&self, shape: &Shape<'a>) -> bool {
        shape.through.iter().any(|one| self.open.contains(one))
    }

    fn build(&mut self, mut shape: Shape<'a>, nodes: &[&'a Node], tag: Option<Tag>) -> Json {
        if let Some(value) = self.given(&shape, nodes) {
            return value;
        }
        if shape.groups.is_empty() {
            return self.leaf(&shape, tag);
        }
        let group = shape.groups.remove(0);
        let mut first = None;
        for branch in self.in_order(group) {
            self.is_cut = false;
            let mut next = shape.clone();
            let tag = tag_of(group.owner, reference(branch)).or_else(|| tag.clone());
            // Tên dùng cho XML và cho trường phân loại là của nhánh được chọn.
            next.name = reference(branch).map(last_name).or(next.name);
            self.schemas.gather(branch, &mut next, 0);
            let value = self.build(next, nodes, tag);
            if self.names_types || self.tries == 0 {
                return value;
            }
            self.tries -= 1;
            if self.schemas.is_valid(&value, nodes, self.side) {
                return value;
            }
            first.get_or_insert(value);
        }
        first.unwrap_or(Json::Null)
    }

    /// Nhánh chỉ có `null` và nhánh quay lại schema đang dựng thì để sau cùng.
    fn in_order(&self, group: Group<'a>) -> Vec<&'a Node> {
        let mut branches: Vec<&Node> = group.branches.iter().collect();
        branches.retain(|branch| !is_never(branch));
        branches.sort_by_cached_key(|branch| {
            let shape = self.schemas.shape(&[branch]);
            let is_null = shape.types() == [Type::Null];
            (self.is_open(&shape), is_null)
        });
        branches
    }

    fn given(&self, shape: &Shape<'a>, nodes: &[&'a Node]) -> Option<Json> {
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

    fn leaf(&mut self, shape: &Shape<'a>, tag: Option<Tag>) -> Json {
        let Some(kind) = shape.main_type() else {
            let is_whole = self.depth <= 1;
            return if is_whole {
                json!({})
            } else {
                self.name_or("any", json!("string"))
            };
        };
        let depth = self.open.len();
        self.open.extend(&shape.through);
        let value = match kind {
            Type::Null => Json::Null,
            Type::Boolean => self.name_or("boolean", json!(self.turn.is_multiple_of(2))),
            Type::Integer => self.name_or("integer", Schemas::sample_integer(shape, self.turn)),
            Type::Number => self.name_or("number", Schemas::sample_number(shape, self.turn)),
            Type::String => {
                let format = shape
                    .find("format")
                    .and_then(Node::text)
                    .unwrap_or("string");
                let text = self.schemas.sample_string(shape, self.turn);
                self.name_or(format, text.into())
            }
            Type::Array => self.array(shape),
            Type::Object => self.object(shape, tag),
        };
        self.open.truncate(depth);
        value
    }

    fn name_or(&self, name: &str, value: Json) -> Json {
        if self.names_types {
            return format!("<{name}>").into();
        }
        value
    }

    fn array(&mut self, shape: &Shape<'a>) -> Json {
        let counts = |key| {
            shape
                .all(key)
                .filter_map(|node: &Node| node.plain()?.parse().ok())
        };
        let least = counts("minItems").max().unwrap_or(0_usize);
        let most = counts("maxItems").min().unwrap_or(usize::MAX);
        let places = shape.all("prefixItems").chain(shape.all("items"));
        let places = places.map(|node| node.list().len()).max().unwrap_or(0);
        let count = least.max(places).max(1).min(most).min(MOST_ITEMS);
        let must_differ = shape.parts.iter().any(|part| part.is_on("uniqueItems"));
        let turn = self.turn;
        let mut items = vec![];
        for index in 0..count {
            let mut schemas: Vec<&Node> = shape
                .parts
                .iter()
                .filter_map(|part| item_schema(part, index))
                .collect();
            if index == 0 {
                schemas.extend(shape.find("contains"));
            }
            if schemas.iter().any(|schema| is_never(schema)) {
                break;
            }
            if must_differ {
                self.turn = turn + index;
            }
            items.extend(self.value(&schemas, index < least));
        }
        self.turn = turn;
        items.into()
    }

    fn object(&mut self, shape: &Shape<'a>, tag: Option<Tag>) -> Json {
        let mut map = Map::new();
        let mut properties = shape.properties();
        let declared = properties.len();
        for name in shape
            .all("required")
            .flat_map(Node::list)
            .filter_map(Node::plain)
        {
            if !properties.iter().any(|(known, _)| *known == name) {
                // Trường bắt buộc nhưng không khai: chỉ biết điều chung cho mọi trường lạ.
                properties.push((name, shape.all("additionalProperties").collect()));
            }
        }
        let tag = tag.or_else(|| {
            let mut parts = shape.parts.iter();
            parts.find_map(|part| tag_name(part, shape.name))
        });
        let most = shape
            .all("maxProperties")
            .filter_map(|node| node.plain()?.parse().ok());
        let most = most.min().unwrap_or(usize::MAX);
        let required = properties
            .iter()
            .filter(|(name, _)| shape.requires(name))
            .count();
        let mut spare = most.saturating_sub(required);
        let room = self.room;
        let mut left = properties.len();
        for (name, schemas) in properties {
            let share = self.room / left.max(1);
            left -= 1;
            let is_required = shape.requires(name);
            let is_useless = || {
                self.depth > DEEPEST_OPTIONAL
                    || share == 0
                    || spare == 0
                    || !allows(shape, name)
                    || schemas.iter().any(|schema| is_never(schema))
                    || self.side == Side::Request
                        && schemas.iter().any(|schema| schema.is_on("deprecated"))
            };
            if self.schemas.is_hidden(&schemas, self.side) || !is_required && is_useless() {
                continue;
            }
            if let Some((_, value)) = tag.as_ref().filter(|(known, _)| known == name) {
                let value = Json::String(value.clone());
                if self.schemas.is_valid(&value, &schemas, self.side) {
                    map.insert(name.to_owned(), value);
                    continue;
                }
            }
            let before = self.room;
            self.room = share;
            let value = self.value(&schemas, is_required);
            self.room = before.saturating_sub(share - self.room.min(share)).max(1);
            if let Some(value) = value {
                spare = spare.saturating_sub(usize::from(!is_required));
                map.insert(name.to_owned(), value);
            }
        }
        self.room = self.room.min(room);
        self.fill_up(shape, declared, &mut map);
        map.into()
    }

    /// Object dạng bảng tra thì không khai tên trường nào, nên thêm một trường để thấy hình dạng.
    fn fill_up(&mut self, shape: &Shape<'a>, declared: usize, map: &mut Map<String, Json>) {
        let least = shape
            .all("minProperties")
            .filter_map(|node| node.plain()?.parse().ok());
        let mut least = least.max().unwrap_or(0_usize).min(MOST_ITEMS);
        let patterned = shape
            .all("patternProperties")
            .flat_map(Node::entries)
            .next();
        let rest: Vec<&Node> = shape.all("additionalProperties").collect();
        let has_shape = patterned.is_some() || rest.iter().any(|schema| schema.is_map());
        if declared == 0 && has_shape {
            least = least.max(1);
        }
        let names: Vec<&Node> = shape.all("propertyNames").collect();
        for turn in 0..least {
            if map.len() >= least {
                break;
            }
            let (name, schemas) = match patterned {
                Some((pattern, schema)) => {
                    let pattern = self.schemas.pattern(pattern);
                    let name = pattern.and_then(|one| one.example(1, 100, turn));
                    (name.unwrap_or_else(|| "key".into()), vec![schema])
                }
                None if names.is_empty() => (format!("key{}", turn + 1), rest.clone()),
                None => {
                    let outside = std::mem::replace(&mut self.turn, turn);
                    let name = self.value(&names, true);
                    self.turn = outside;
                    let name = name.as_ref().and_then(Json::as_str).unwrap_or("key");
                    (name.to_owned(), rest.clone())
                }
            };
            if !allows(shape, &name) {
                break;
            }
            let Some(value) = self.value(&schemas, true) else {
                break;
            };
            map.insert(name, value);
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

/// Giá trị nhỏ nhất đúng kiểu, dùng khi không thể đi sâu hơn.
fn smallest(shape: &Shape) -> Json {
    let types = shape.types();
    if types.contains(&Type::Null) {
        return Json::Null;
    }
    match shape.main_type() {
        Some(Type::Array) => json!([]),
        Some(Type::Boolean) => json!(true),
        Some(Type::Integer | Type::Number) => json!(1),
        Some(Type::String) => json!("string"),
        Some(Type::Null) => Json::Null,
        Some(Type::Object) | None => json!({}),
    }
}

/// Một phần có `additionalProperties: false` thì cấm cả trường khai ở phần khác.
fn allows(shape: &Shape, name: &str) -> bool {
    shape.parts.iter().all(|part| {
        let closed = part.get("additionalProperties").is_some_and(is_never);
        let has_name = part.get("properties").is_some_and(|all| all.has(name));
        !closed || has_name || part.has("patternProperties")
    })
}

/// Khi schema được chọn qua `oneOf` có `discriminator`.
fn tag_of(owner: &Node, reference: Option<&str>) -> Option<Tag> {
    tag_name(owner, Some(last_name(reference?)))
}

/// Tên của schema `name` trong trường phân loại mà `owner` khai.
fn tag_name(owner: &Node, name: Option<&str>) -> Option<Tag> {
    let discriminator = owner.get("discriminator")?;
    // Swagger 2.0 ghi thẳng tên trường.
    let property = discriminator
        .text()
        .or_else(|| discriminator.get("propertyName")?.text())?;
    let name = name?;
    let mapping = discriminator
        .get("mapping")
        .map(Node::entries)
        .unwrap_or_default();
    let known = mapping.iter().find(|(_, target)| {
        target
            .text()
            .is_some_and(|target| last_name(target) == name)
    });
    let value = known.map_or(name, |(key, _)| key);
    Some((property.to_owned(), value.to_owned()))
}
