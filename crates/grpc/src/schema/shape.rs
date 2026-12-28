//! The shape of a message, for suggestions and error underlining while editing.

use prost_reflect::{EnumDescriptor, FieldDescriptor, Kind, MessageDescriptor, OneofDescriptor};
use serde::Serialize;
use ts_rs::TS;

use super::{Schema, comment};

/// Every type reachable from `root`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcShape")]
pub struct Shape {
    pub root: String,
    pub messages: Vec<MessageShape>,
    pub enums: Vec<EnumShape>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcMessageShape")]
pub struct MessageShape {
    pub name: String,
    pub comment: String,
    pub fields: Vec<FieldShape>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcFieldShape")]
pub struct FieldShape {
    pub name: String,
    pub json_name: String,
    pub number: u32,
    /// The type of the value; for a map, the type of the map value.
    pub value: ValueShape,
    pub repeated: bool,
    /// The key type when the field is a map.
    pub map_key: Option<String>,
    pub oneof: Option<String>,
    pub comment: String,
    pub deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", content = "type", rename_all = "camelCase")]
#[ts(rename = "GrpcValueShape")]
pub enum ValueShape {
    /// The scalar type name, such as `int64`, `string`, `bytes`.
    Scalar(String),
    Message(String),
    Enum(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcEnumShape")]
pub struct EnumShape {
    pub name: String,
    pub comment: String,
    pub values: Vec<EnumValueShape>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcEnumValue")]
pub struct EnumValueShape {
    pub name: String,
    pub number: i32,
    pub comment: String,
    pub deprecated: bool,
}

impl Schema {
    pub fn shape(&self, name: &str) -> Option<Shape> {
        let root = self.message(name)?;
        let mut shape = Shape {
            root: root.full_name().to_owned(),
            ..Shape::default()
        };
        let mut waiting = vec![root];
        while let Some(message) = waiting.pop() {
            if shape
                .messages
                .iter()
                .any(|one| one.name == message.full_name())
            {
                continue;
            }
            let file = message.parent_file_descriptor_proto();
            let fields = declared(&message)
                .map(|field| {
                    let map_key = field.is_map().then(|| {
                        let entry = field.kind();
                        let entry = entry
                            .as_message()
                            .map(MessageDescriptor::map_entry_key_field);
                        entry.map(|key| scalar(&key.kind())).unwrap_or_default()
                    });
                    let kind = match field.kind() {
                        Kind::Message(entry) if field.is_map() => {
                            entry.map_entry_value_field().kind()
                        }
                        kind => kind,
                    };
                    let value = match kind {
                        Kind::Message(inner) => {
                            let name = inner.full_name().to_owned();
                            waiting.push(inner);
                            ValueShape::Message(name)
                        }
                        Kind::Enum(inner) => {
                            if !shape.enums.iter().any(|one| one.name == inner.full_name()) {
                                shape.enums.push(enum_shape(&inner));
                            }
                            ValueShape::Enum(inner.full_name().to_owned())
                        }
                        kind => ValueShape::Scalar(scalar(&kind)),
                    };
                    FieldShape {
                        name: field.name().to_owned(),
                        json_name: field.json_name().to_owned(),
                        number: field.number(),
                        value,
                        repeated: field.is_list(),
                        map_key,
                        oneof: real_oneof(&field).map(|oneof| oneof.name().to_owned()),
                        comment: comment(
                            field.parent_message().parent_file_descriptor_proto(),
                            field.path(),
                        ),
                        deprecated: field
                            .field_descriptor_proto()
                            .options
                            .as_ref()
                            .is_some_and(|options| options.deprecated()),
                    }
                })
                .collect();
            shape.messages.push(MessageShape {
                name: message.full_name().to_owned(),
                comment: comment(file, message.path()),
                fields,
            });
        }
        Some(shape)
    }
}

/// Fields in the order declared in the .proto, not by number.
pub(crate) fn declared(message: &MessageDescriptor) -> impl Iterator<Item = FieldDescriptor> + '_ {
    let fields = &message.descriptor_proto().field;
    fields
        .iter()
        .filter_map(|field| message.get_field(u32::try_from(field.number()).ok()?))
}

/// A proto3 `optional` is a synthetic oneof.
pub(crate) fn real_oneof(field: &FieldDescriptor) -> Option<OneofDescriptor> {
    field
        .containing_oneof()
        .filter(|oneof| !oneof.is_synthetic())
}

fn enum_shape(found: &EnumDescriptor) -> EnumShape {
    let file = found.parent_file_descriptor_proto();
    EnumShape {
        name: found.full_name().to_owned(),
        comment: comment(file, found.path()),
        values: found
            .values()
            .map(|value| EnumValueShape {
                name: value.name().to_owned(),
                number: value.number(),
                comment: comment(file, value.path()),
                deprecated: value
                    .enum_value_descriptor_proto()
                    .options
                    .as_ref()
                    .is_some_and(|options| options.deprecated()),
            })
            .collect(),
    }
}

pub(crate) fn scalar(kind: &Kind) -> String {
    match kind {
        Kind::Double => "double",
        Kind::Float => "float",
        Kind::Int32 => "int32",
        Kind::Int64 => "int64",
        Kind::Uint32 => "uint32",
        Kind::Uint64 => "uint64",
        Kind::Sint32 => "sint32",
        Kind::Sint64 => "sint64",
        Kind::Fixed32 => "fixed32",
        Kind::Fixed64 => "fixed64",
        Kind::Sfixed32 => "sfixed32",
        Kind::Sfixed64 => "sfixed64",
        Kind::Bool => "bool",
        Kind::String => "string",
        Kind::Bytes => "bytes",
        Kind::Message(_) => "message",
        Kind::Enum(_) => "enum",
    }
    .to_owned()
}
