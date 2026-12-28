//! A sample message to edit, and types written back in .proto form.

use std::{fmt::Write, time::SystemTime};

use prost_reflect::{EnumDescriptor, Kind, MessageDescriptor};
use serde_json::{Map, Value, json};

use super::{Schema, declared, real_oneof, scalar};

/// A sample with more fields than this drops levels: widely branching types grow exponentially with depth.
const MOST_FIELDS: usize = 2000;
const DEEPEST_WHEN_CUT: usize = 16;

impl Schema {
    /// A sample message to edit: one fitting value per field. For very large types, lower levels are `{}`.
    pub fn sample(&self, name: &str) -> Option<String> {
        let message = self.message(name)?;
        let cut = (2..=DEEPEST_WHEN_CUT).rev();
        let value = std::iter::once(usize::MAX)
            .chain(cut)
            .find_map(|levels| Sampler::new(levels, MOST_FIELDS).message(&message))
            .or_else(|| Sampler::new(1, usize::MAX).message(&message))?;
        serde_json::to_string_pretty(&value).ok()
    }

    /// The type written back in .proto form.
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

struct Sampler {
    /// Messages being written, so a type containing itself stops at the first repeat.
    open: Vec<String>,
    /// Number of message levels written out.
    levels: usize,
    /// How many more fields may be written.
    left: usize,
}

impl Sampler {
    fn new(levels: usize, left: usize) -> Self {
        Self {
            open: vec![],
            levels,
            left,
        }
    }

    /// `None` once the field budget is used up.
    fn message(&mut self, message: &MessageDescriptor) -> Option<Value> {
        if let Some(value) = known_sample(message.full_name()) {
            return Some(value);
        }
        let mut out = Map::new();
        if self.open.len() == self.levels {
            return Some(Value::Object(out));
        }
        self.open.push(message.full_name().to_owned());
        let mut taken = vec![];
        for field in declared(message) {
            self.left = self.left.checked_sub(1)?;
            if let Some(oneof) = real_oneof(&field) {
                if taken.contains(&oneof.name().to_owned()) {
                    continue;
                }
                taken.push(oneof.name().to_owned());
            }
            let map = match field.kind() {
                Kind::Message(entry) if field.is_map() => Some(entry),
                _ => None,
            };
            let kind = map.as_ref().map_or_else(
                || field.kind(),
                |entry| entry.map_entry_value_field().kind(),
            );
            if self.repeats(&kind) {
                continue;
            }
            let value = self.value(&kind)?;
            let value = match map {
                Some(entry) => {
                    let key = key_sample(&entry.map_entry_key_field().kind());
                    json!({ key: value })
                }
                None if field.is_list() => json!([value]),
                None => value,
            };
            out.insert(field.name().to_owned(), value);
        }
        self.open.pop();
        Some(Value::Object(out))
    }

    fn repeats(&self, kind: &Kind) -> bool {
        matches!(kind, Kind::Message(inner) if self.open.iter().any(|one| one == inner.full_name()))
    }

    fn value(&mut self, kind: &Kind) -> Option<Value> {
        Some(match kind {
            Kind::Message(inner) => return self.message(inner),
            Kind::Enum(found) => enum_sample(found),
            Kind::Bool => json!(false),
            Kind::String | Kind::Bytes => json!(""),
            Kind::Double | Kind::Float => json!(0.0),
            Kind::Int64 | Kind::Uint64 | Kind::Sint64 | Kind::Fixed64 | Kind::Sfixed64 => {
                json!("0")
            }
            _ => json!(0),
        })
    }
}

fn enum_sample(found: &EnumDescriptor) -> Value {
    if found.full_name() == "google.protobuf.NullValue" {
        return Value::Null;
    }
    // The first value is usually "unset".
    let value = found.values().nth(1).or_else(|| found.values().next());
    value.map_or(json!(0), |value| json!(value.name()))
}

fn key_sample(kind: &Kind) -> &'static str {
    match kind {
        Kind::String => "key",
        Kind::Bool => "true",
        _ => "0",
    }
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
