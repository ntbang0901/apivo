//! Message mẫu để sửa, và kiểu viết lại ở dạng .proto.

use std::{fmt::Write, time::SystemTime};

use prost_reflect::{Kind, MessageDescriptor};
use serde_json::{Map, Value, json};

use super::{Schema, declared, real_oneof, scalar};

impl Schema {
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
