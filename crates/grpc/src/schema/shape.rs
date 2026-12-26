//! Hình của một message, cho gợi ý và gạch lỗi lúc soạn, message mẫu, và bản viết lại kiểu .proto.

use std::{fmt::Write, time::SystemTime};

use prost_reflect::{EnumDescriptor, FieldDescriptor, Kind, MessageDescriptor, OneofDescriptor};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;

use super::{Schema, comment};

/// Mọi kiểu đi tới được từ `root`.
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
    /// Kiểu của giá trị; với map là kiểu của giá trị trong map.
    pub value: ValueShape,
    pub repeated: bool,
    /// Kiểu của khóa khi trường là map.
    pub map_key: Option<String>,
    pub oneof: Option<String>,
    pub comment: String,
    pub deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", content = "type", rename_all = "camelCase")]
#[ts(rename = "GrpcValueShape")]
pub enum ValueShape {
    /// Tên kiểu vô hướng như `int64`, `string`, `bytes`.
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

    /// Một message mẫu để sửa: mỗi trường một giá trị hợp kiểu.
    pub fn sample(&self, name: &str) -> Option<String> {
        let message = self.message(name)?;
        let value = sample(&message, &mut vec![]);
        serde_json::to_string_pretty(&value).ok()
    }

    /// Kiểu viết lại ở dạng .proto.
    pub fn describe(&self, name: &str) -> Option<String> {
        if let Some(message) = self.message(name) {
            let mut text = format!("message {} {{\n", message.full_name());
            for field in declared(&message) {
                let kind = match field.kind() {
                    Kind::Message(entry) if field.is_map() => format!(
                        "map<{}, {}>",
                        type_name(&entry.map_entry_key_field().kind()),
                        type_name(&entry.map_entry_value_field().kind())
                    ),
                    kind if field.is_list() => format!("repeated {}", type_name(&kind)),
                    kind => type_name(&kind),
                };
                let _ = writeln!(text, "  {kind} {} = {};", field.name(), field.number());
            }
            text.push_str("}\n");
            return Some(text);
        }
        let found = self.pool.get_enum_by_name(name)?;
        let mut text = format!("enum {} {{\n", found.full_name());
        for value in found.values() {
            let _ = writeln!(text, "  {} = {};", value.name(), value.number());
        }
        text.push_str("}\n");
        Some(text)
    }
}

/// Các trường theo thứ tự khai trong .proto, không phải theo số.
pub(crate) fn declared(message: &MessageDescriptor) -> impl Iterator<Item = FieldDescriptor> + '_ {
    let fields = &message.descriptor_proto().field;
    fields
        .iter()
        .filter_map(|field| message.get_field(u32::try_from(field.number()).ok()?))
}

/// `optional` của proto3 là một oneof giả.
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

fn type_name(kind: &Kind) -> String {
    match kind {
        Kind::Message(message) => message.full_name().to_owned(),
        Kind::Enum(found) => found.full_name().to_owned(),
        kind => scalar(kind),
    }
}

/// `open` là các message đang viết dở, để kiểu lồng chính nó dừng ở lần lặp đầu.
fn sample(message: &MessageDescriptor, open: &mut Vec<String>) -> Value {
    if let Some(value) = known_sample(message.full_name()) {
        return value;
    }
    open.push(message.full_name().to_owned());
    let mut out = Map::new();
    let mut taken = vec![];
    for field in declared(message) {
        if let Some(oneof) = real_oneof(&field) {
            if taken.contains(&oneof.name().to_owned()) {
                continue;
            }
            taken.push(oneof.name().to_owned());
        }
        let value = match field.kind() {
            Kind::Message(entry) if field.is_map() => {
                let key = match entry.map_entry_key_field().kind() {
                    Kind::String => "khóa",
                    Kind::Bool => "true",
                    _ => "0",
                };
                value_sample(&entry.map_entry_value_field().kind(), open)
                    .map(|value| json!({ key: value }))
            }
            kind if field.is_list() => value_sample(&kind, open).map(|value| json!([value])),
            kind => value_sample(&kind, open),
        };
        if let Some(value) = value {
            out.insert(field.name().to_owned(), value);
        }
    }
    open.pop();
    Value::Object(out)
}

fn value_sample(kind: &Kind, open: &mut Vec<String>) -> Option<Value> {
    Some(match kind {
        Kind::Message(inner) => {
            if open.iter().any(|one| one == inner.full_name()) {
                return None;
            }
            sample(inner, open)
        }
        // Giá trị đầu thường là "chưa đặt".
        Kind::Enum(found) => {
            let value = found.values().nth(1).or_else(|| found.values().next())?;
            if found.full_name() == "google.protobuf.NullValue" {
                Value::Null
            } else {
                json!(value.name())
            }
        }
        Kind::Bool => json!(false),
        Kind::String | Kind::Bytes => json!(""),
        Kind::Double | Kind::Float => json!(0.0),
        Kind::Int64 | Kind::Uint64 | Kind::Sint64 | Kind::Fixed64 | Kind::Sfixed64 => json!("0"),
        _ => json!(0),
    })
}

fn known_sample(name: &str) -> Option<Value> {
    Some(match name.strip_prefix("google.protobuf.")? {
        "Timestamp" => json!(prost_types::Timestamp::from(SystemTime::now()).to_string()),
        "Duration" => json!("1s"),
        "FieldMask" | "StringValue" | "BytesValue" => json!(""),
        "Struct" | "Any" | "Empty" => json!({}),
        "ListValue" => json!([]),
        "Value" => Value::Null,
        "BoolValue" => json!(false),
        "DoubleValue" | "FloatValue" => json!(0.0),
        "Int64Value" | "UInt64Value" => json!("0"),
        "Int32Value" | "UInt32Value" => json!(0),
        _ => return None,
    })
}
