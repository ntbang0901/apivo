//! Mẫu cho mảng và object, tính cả giới hạn số phần tử.

use serde_json::{Map, Value as Json};

use super::{DEEPEST_OPTIONAL, MOST_ITEMS, Sampler, Tag, tag_name};
use crate::{
    read::Node,
    schema::{Shape, Side, check::item_schema, is_never},
};

impl<'a> Sampler<'_, 'a> {
    pub(super) fn array(&mut self, shape: &Shape<'a>) -> Json {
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

    pub(super) fn object(&mut self, shape: &Shape<'a>, tag: Option<Tag>) -> Json {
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

/// Một phần có `additionalProperties: false` thì cấm cả trường khai ở phần khác.
fn allows(shape: &Shape, name: &str) -> bool {
    shape.parts.iter().all(|part| {
        let closed = part.get("additionalProperties").is_some_and(is_never);
        let has_name = part.get("properties").is_some_and(|all| all.has(name));
        !closed || has_name || part.has("patternProperties")
    })
}
