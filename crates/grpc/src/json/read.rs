//! Turns the JSON the user wrote into a message.

use std::collections::HashMap;

use prost::Message;
use prost_reflect::{DynamicMessage, FieldDescriptor, Kind, MapKey, MessageDescriptor, Value};

use super::{
    ReadError,
    parse::{self, Json, Node, error},
};
use crate::schema::{declared, real_oneof, scalar};

/// The encoded bytes of the message `text` written as type `kind`. Empty is an empty message.
pub fn read(kind: &MessageDescriptor, text: &str) -> Result<Vec<u8>, ReadError> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let node = parse::parse(text)?;
    Ok(Reader { text }.message(kind, &node)?.encode_to_vec())
}

pub(super) struct Reader<'a> {
    pub(super) text: &'a str,
}

impl Reader<'_> {
    pub(super) fn fail(&self, node: &Node, message: impl Into<String>) -> ReadError {
        error(self.text, node.at, message)
    }

    pub(super) fn message(
        &self,
        kind: &MessageDescriptor,
        node: &Node,
    ) -> Result<DynamicMessage, ReadError> {
        if let Some(name) = kind.full_name().strip_prefix("google.protobuf.") {
            match name {
                "Timestamp" | "Duration" | "FieldMask" | "Struct" | "Value" | "ListValue" => {
                    return self.known(kind, node);
                }
                "DoubleValue" | "FloatValue" | "Int64Value" | "UInt64Value" | "Int32Value"
                | "UInt32Value" | "BoolValue" | "StringValue" | "BytesValue" => {
                    let mut message = DynamicMessage::new(kind.clone());
                    if let Some(field) = kind.get_field(1) {
                        message.set_field(&field, self.single(&field, &field.kind(), node)?);
                    }
                    return Ok(message);
                }
                "Any" => return self.any(kind, node),
                _ => {}
            }
        }
        let Json::Object(entries) = &node.value else {
            return Err(self.fail(
                node,
                format!("a {} object is expected here", kind.full_name()),
            ));
        };
        self.fields(kind, entries.iter())
    }

    fn fields<'n>(
        &self,
        kind: &MessageDescriptor,
        entries: impl Iterator<Item = &'n (usize, String, Node)>,
    ) -> Result<DynamicMessage, ReadError> {
        let mut message = DynamicMessage::new(kind.clone());
        let mut written = vec![];
        let mut oneofs: Vec<(String, String)> = vec![];
        for (at, key, value) in entries {
            let field = find(kind, key).ok_or_else(|| {
                let text = format!("{} has no field `{key}`", kind.full_name());
                error(self.text, *at, text)
            })?;
            if written.contains(&field.number()) {
                return Err(error(
                    self.text,
                    *at,
                    format!("the field `{}` is written twice", field.name()),
                ));
            }
            written.push(field.number());
            if value.value == Json::Null && !takes_null(&field) {
                continue;
            }
            if let Some(oneof) = real_oneof(&field) {
                let other = oneofs.iter().find(|(name, _)| name == oneof.name());
                if let Some((_, other)) = other {
                    let text = format!(
                        "`{}` and `{other}` both belong to `{}`; set only one",
                        field.name(),
                        oneof.name()
                    );
                    return Err(error(self.text, *at, text));
                }
                oneofs.push((oneof.name().to_owned(), field.name().to_owned()));
            }
            let read = self.field(&field, value)?;
            message.set_field(&field, read);
        }
        Ok(message)
    }

    fn field(&self, field: &FieldDescriptor, node: &Node) -> Result<Value, ReadError> {
        if field.is_map() {
            let Kind::Message(entry) = field.kind() else {
                return Err(self.fail(node, "could not read the map"));
            };
            let Json::Object(entries) = &node.value else {
                return Err(self.fail(
                    node,
                    format!("`{}` is a map and needs an object", field.name()),
                ));
            };
            let key_field = entry.map_entry_key_field();
            let value_field = entry.map_entry_value_field();
            let mut map = HashMap::new();
            for (at, key, value) in entries {
                let key = map_key(&key_field.kind(), key).ok_or_else(|| {
                    let kind = scalar(&key_field.kind());
                    error(
                        self.text,
                        *at,
                        format!("the key `{key}` is not a valid {kind}"),
                    )
                })?;
                let value = self.single(&value_field, &value_field.kind(), value)?;
                if map.insert(key, value).is_some() {
                    return Err(error(self.text, *at, "a map key is repeated"));
                }
            }
            return Ok(Value::Map(map));
        }
        if field.is_list() {
            let Json::Array(items) = &node.value else {
                return Err(self.fail(
                    node,
                    format!("`{}` is repeated and needs an array", field.name()),
                ));
            };
            let items = items
                .iter()
                .map(|item| self.single(field, &field.kind(), item))
                .collect::<Result<_, _>>()?;
            return Ok(Value::List(items));
        }
        self.single(field, &field.kind(), node)
    }

    /// Types with their own notation that the library already handles.
    fn known(&self, kind: &MessageDescriptor, node: &Node) -> Result<DynamicMessage, ReadError> {
        DynamicMessage::deserialize(kind.clone(), node.plain()).map_err(|_| {
            let form = match kind.name() {
                "Timestamp" => "a time like 2026-01-31T08:00:00Z",
                "Duration" => "a duration like 1.5s",
                "FieldMask" => "a comma separated list of field names",
                "ListValue" => "an array",
                "Struct" => "an object",
                _ => "a JSON value",
            };
            self.fail(node, format!("{form} is expected here"))
        })
    }

    fn any(&self, kind: &MessageDescriptor, node: &Node) -> Result<DynamicMessage, ReadError> {
        let mut any = DynamicMessage::new(kind.clone());
        let Json::Object(entries) = &node.value else {
            return Err(self.fail(node, "Any needs an object with \"@type\""));
        };
        if entries.is_empty() {
            return Ok(any);
        }
        let url = entries.iter().find(|(_, key, _)| key == "@type");
        let Some((
            _,
            _,
            Node {
                value: Json::String(url),
                ..
            },
        )) = url
        else {
            return Err(self.fail(node, "Any needs \"@type\" to be a type name"));
        };
        let name = url.rsplit('/').next().unwrap_or(url);
        let rest: Vec<_> = entries
            .iter()
            .filter(|(_, key, _)| key != "@type")
            .collect();
        let value = rest.iter().find(|(_, key, _)| key == "value");
        let data = match kind.parent_pool().get_message_by_name(name) {
            Some(inner) => {
                let special = inner.full_name().starts_with("google.protobuf.")
                    && inner.full_name() != "google.protobuf.Empty";
                match value {
                    Some((_, _, value)) if special && rest.len() == 1 => {
                        self.message(&inner, value)?.encode_to_vec()
                    }
                    _ => self.fields(&inner, rest.into_iter())?.encode_to_vec(),
                }
            }
            // An unknown type only accepts what the app prints: raw bytes.
            None => {
                let data = match value {
                    Some((_, _, value)) if rest.len() == 1 => self.bytes(value),
                    _ => None,
                };
                data.ok_or_else(|| {
                    self.fail(node, format!("the type {name} is not in the definitions"))
                })?
                .to_vec()
            }
        };
        any.set_field_by_name("type_url", Value::String(url.clone()));
        any.set_field_by_name("value", Value::Bytes(data.into()));
        Ok(any)
    }
}

/// The name in the .proto first, then the `lowerCamelCase` name.
fn find(kind: &MessageDescriptor, key: &str) -> Option<FieldDescriptor> {
    kind.get_field_by_name(key)
        .or_else(|| declared(kind).find(|field| field.json_name() == key))
}

/// `null` usually means "leave the default", except for the two types where `null` is itself a value.
fn takes_null(field: &FieldDescriptor) -> bool {
    if field.is_list() || field.is_map() {
        return false;
    }
    match field.kind() {
        Kind::Message(message) => message.full_name() == "google.protobuf.Value",
        Kind::Enum(found) => found.full_name() == "google.protobuf.NullValue",
        _ => false,
    }
}

fn map_key(kind: &Kind, key: &str) -> Option<MapKey> {
    Some(match kind {
        Kind::String => MapKey::String(key.to_owned()),
        Kind::Bool => MapKey::Bool(key.parse().ok()?),
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => MapKey::I32(key.parse().ok()?),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => MapKey::I64(key.parse().ok()?),
        Kind::Uint32 | Kind::Fixed32 => MapKey::U32(key.parse().ok()?),
        Kind::Uint64 | Kind::Fixed64 => MapKey::U64(key.parse().ok()?),
        _ => return None,
    })
}
