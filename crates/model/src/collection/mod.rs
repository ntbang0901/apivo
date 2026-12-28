mod event;
mod node;

use s1post_core::{Auth, Variable};
use serde_json::{Map, Value};

use crate::{
    Extra, ModelError,
    json::{self, keep_rest, merge, put, scalar, variables, write_variables},
    text::decode,
};

pub use event::{Event, Listen};
use node::Common;
pub use node::{CallDef, Folder, Item, Node};

const SCHEMA: &str = "https://schema.getpostman.com/json/collection/v2.1.0/collection.json";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collection {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<Value>,
    pub nodes: Vec<Node>,
    pub events: Vec<Event>,
    pub variables: Vec<Variable>,
    pub auth: Option<Auth>,
    pub settings: Settings,
    pub extra: Extra,
}

/// The app's own key in `protocolProfileBehavior`, holding the saved proxy of a collection or folder.
pub const PROXY_KEY: &str = "s1postProxy";

/// `protocolProfileBehavior`: the send settings of a collection, folder or request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings(pub Map<String, Value>);

impl Settings {
    /// Inherited key by key: a key present here wins over the parent's.
    pub fn over(&self, parent: &Settings) -> Settings {
        let mut settings = parent.0.clone();
        settings.extend(self.0.clone());
        Settings(settings)
    }
}

impl Collection {
    /// Reads a v2.1 or v2.0 file. Accepts a BOM, UTF-16 and the `{"collection": {…}}` wrapper.
    pub fn parse(text: &[u8]) -> Result<Self, ModelError> {
        Self::from_value(&json::parse(&decode(text)?)?)
    }

    pub fn from_value(value: &Value) -> Result<Self, ModelError> {
        let root = match value.as_object() {
            Some(map) => match map.get("collection").and_then(Value::as_object) {
                Some(inner) if !map.contains_key("item") => inner,
                _ => map,
            },
            None => return Err(not_a_collection(&Map::new())),
        };
        if !root.contains_key("item") && !root.get("info").is_some_and(is_collection_info) {
            return Err(not_a_collection(root));
        }

        let mut collection = Self::default();
        let mut common = Common::default();
        let info = root.get("info").and_then(Value::as_object);
        for (key, value) in info.into_iter().flatten() {
            match key.as_str() {
                "_postman_id" => common.id = scalar(value),
                "schema" => {}
                "name" | "description" if common.read(key, value) => {}
                _ => {
                    common.info.insert(key.clone(), value.clone());
                }
            }
        }
        for (key, value) in root {
            let known = match key.as_str() {
                "info" => value.is_object() || value.is_null(),
                "item" => {
                    collection.nodes = Node::list(value)?;
                    true
                }
                "variable" => match variables(value) {
                    Some(list) => {
                        collection.variables = list;
                        true
                    }
                    None => false,
                },
                // A file without `info` writes these three keys at the root.
                "id" if common.id.is_some() => false,
                "name" if !common.name.is_empty() => false,
                "description" if common.description.is_some() => false,
                _ => common.read(key, value),
            };
            if !known {
                common.extra.insert(key.clone(), value.clone());
            }
        }
        keep_rest(&mut common.extra, "info", common.info);
        Ok(Self {
            id: common.id,
            name: common.name,
            description: common.description,
            events: common.events,
            auth: common.auth,
            settings: common.settings,
            extra: common.extra,
            ..collection
        })
    }

    /// Writes the v2.1 form.
    pub fn to_value(&self) -> Value {
        let mut info = Map::new();
        put(&mut info, "_postman_id", self.id.as_deref());
        put(&mut info, "name", Some(self.name.as_str()));
        put(&mut info, "description", self.description.clone());
        put(&mut info, "schema", Some(SCHEMA));
        let mut map = Map::new();
        map.insert("info".into(), info.into());
        put(&mut map, "item", Some(Node::list_to_value(&self.nodes)));
        node::write_shared(&mut map, &self.events, &self.auth, &self.settings);
        write_variables(&mut map, &self.variables);
        merge(&mut map, &self.extra);
        Value::Object(map)
    }
}

/// `info` also appears in OpenAPI files, where the name is in `title`.
fn is_collection_info(info: &Value) -> bool {
    ["name", "schema", "_postman_id"]
        .iter()
        .any(|key| info.get(key).is_some())
}

fn not_a_collection(root: &Map<String, Value>) -> ModelError {
    let has = |key: &str| root.contains_key(key);
    ModelError::Shape(
        if has("values") {
            "this is an environment or globals file, not a collection"
        } else if has("requests") {
            "the v1 collection format is not supported; export it again as v2.1"
        } else if has("openapi") || has("swagger") {
            "this is an OpenAPI file, not a collection"
        } else {
            "this is not a Postman collection: there is no `item` list"
        }
        .into(),
    )
}
