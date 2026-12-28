use s1post_core::Auth;
use serde_json::{Map, Value};

use super::{Event, Settings};
use crate::{
    Extra, ModelError, RequestDef, auth,
    json::{merge, put, put_list, scalar},
};

// There are far fewer folders than requests, so `Folder` needs no `Box`.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Folder(Folder),
    Item(Box<Item>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<Value>,
    pub nodes: Vec<Node>,
    pub events: Vec<Event>,
    pub auth: Option<Auth>,
    pub settings: Settings,
    pub extra: Extra,
}

/// A saved request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<Value>,
    pub request: RequestDef,
    pub events: Vec<Event>,
    pub settings: Settings,
    /// The examples, kept as JSON.
    pub responses: Vec<Value>,
    pub extra: Extra,
    /// Set when the item is not HTTP. Such an item is not written to collection JSON.
    pub call: Option<CallDef>,
}

/// The own part of a non-HTTP item, understood by a `Caller` of the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct CallDef {
    /// The protocol, such as `grpc`.
    pub kind: String,
    /// The item's document; every string in it gets variables substituted before the call.
    pub doc: Value,
    /// Pieces of text substituted at the moment they are used, such as each message.
    pub raw: Vec<String>,
}

/// The keys a collection, folder and request all have.
#[derive(Default)]
pub(super) struct Common {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<Value>,
    pub events: Vec<Event>,
    pub auth: Option<Auth>,
    pub settings: Settings,
    pub extra: Extra,
    /// Unknown keys in `info`; only a collection has them.
    pub info: Extra,
}

impl Common {
    /// `false` when a key is unknown or a value has a form that is not understood: the caller has to keep it.
    pub fn read(&mut self, key: &str, value: &Value) -> bool {
        match key {
            "id" => match scalar(value) {
                Some(id) => self.id = Some(id),
                None => return value.is_null(),
            },
            // Still returns `false` so this key is written back under its old name.
            "_postman_id" => {
                self.id = self.id.take().or_else(|| scalar(value));
                return false;
            }
            "name" => match scalar(value) {
                Some(name) => self.name = name,
                None => return value.is_null(),
            },
            "description" => self.description = Some(value.clone()).filter(|v| !v.is_null()),
            "event" => match Event::list(value) {
                Some(events) => self.events = events,
                None => return false,
            },
            "auth" => self.auth = auth::read(value, &mut self.extra),
            "protocolProfileBehavior" => match value {
                Value::Object(map) => self.settings = Settings(map.clone()),
                _ => return value.is_null(),
            },
            _ => return false,
        }
        true
    }
}

impl Node {
    pub(super) fn list(value: &Value) -> Result<Vec<Self>, ModelError> {
        let items = match value {
            Value::Array(items) => items.as_slice(),
            Value::Object(_) => std::slice::from_ref(value),
            _ => &[],
        };
        items
            .iter()
            .filter_map(Value::as_object)
            .map(Self::from_map)
            .collect()
    }

    fn from_map(map: &Map<String, Value>) -> Result<Self, ModelError> {
        let is_folder = map
            .get("item")
            .is_some_and(|item| item.is_array() || item.is_object());
        let mut common = Common::default();
        let mut nodes = vec![];
        let mut request = None;
        let mut responses = vec![];
        for (key, value) in map {
            let known = match (key.as_str(), value) {
                ("item", _) if is_folder => {
                    nodes = Self::list(value)?;
                    true
                }
                ("request" | "response" | "item", Value::Null) => true,
                ("request", Value::Object(_) | Value::String(_)) if !is_folder => {
                    request = Some(RequestDef::from_value(value)?);
                    true
                }
                ("response", Value::Array(list)) if !is_folder => {
                    responses = list.clone();
                    true
                }
                // A request keeps auth inside `request`, so `auth` at this level is an unknown key.
                ("auth", _) if !is_folder => false,
                _ => common.read(key, value),
            };
            if !known {
                common.extra.insert(key.clone(), value.clone());
            }
        }
        Ok(if is_folder {
            Self::Folder(Folder {
                id: common.id,
                name: common.name,
                description: common.description,
                nodes,
                events: common.events,
                auth: common.auth,
                settings: common.settings,
                extra: common.extra,
            })
        } else {
            Self::Item(Box::new(Item {
                id: common.id,
                name: common.name,
                description: common.description,
                request: request.unwrap_or_else(|| RequestDef {
                    method: "GET".into(),
                    ..RequestDef::default()
                }),
                events: common.events,
                settings: common.settings,
                responses,
                extra: common.extra,
                call: None,
            }))
        })
    }

    pub(super) fn list_to_value(nodes: &[Self]) -> Vec<Value> {
        let written = nodes
            .iter()
            .filter(|node| !matches!(node, Self::Item(item) if item.call.is_some()));
        written.map(Self::to_value).collect()
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        let extra = match self {
            Self::Folder(folder) => {
                put(&mut map, "id", folder.id.as_deref());
                put(&mut map, "name", Some(folder.name.as_str()));
                put(&mut map, "description", folder.description.clone());
                put(&mut map, "item", Some(Self::list_to_value(&folder.nodes)));
                write_shared(&mut map, &folder.events, &folder.auth, &folder.settings);
                &folder.extra
            }
            Self::Item(item) => {
                put(&mut map, "id", item.id.as_deref());
                put(&mut map, "name", Some(item.name.as_str()));
                put(&mut map, "description", item.description.clone());
                write_shared(&mut map, &item.events, &None, &item.settings);
                put(&mut map, "request", Some(item.request.to_value()));
                put_list(&mut map, "response", item.responses.clone());
                &item.extra
            }
        };
        merge(&mut map, extra);
        Value::Object(map)
    }
}

pub(super) fn write_shared(
    map: &mut Map<String, Value>,
    events: &[Event],
    auth: &Option<Auth>,
    settings: &Settings,
) {
    put_list(map, "event", events.iter().map(Event::to_value).collect());
    put(map, "auth", auth.as_ref().map(auth::write));
    if !settings.0.is_empty() {
        map.insert("protocolProfileBehavior".into(), settings.0.clone().into());
    }
}
