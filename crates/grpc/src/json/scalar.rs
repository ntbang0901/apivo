//! A single value: number, string, bytes, enum.

use base64::{
    Engine, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use bytes::Bytes;
use prost_reflect::{EnumDescriptor, FieldDescriptor, Kind, Value};

use super::{
    ReadError,
    parse::{Json, Node},
    read::Reader,
};
use crate::schema::scalar;

impl Reader<'_> {
    /// One value, not repeated or map.
    pub(super) fn single(
        &self,
        field: &FieldDescriptor,
        kind: &Kind,
        node: &Node,
    ) -> Result<Value, ReadError> {
        let wrong = || {
            let wanted = match kind {
                Kind::Message(message) => message.full_name().to_owned(),
                Kind::Enum(found) => found.full_name().to_owned(),
                kind => scalar(kind),
            };
            self.fail(node, format!("`{}` needs a {wanted} value", field.name()))
        };
        let number = |low: i128, high: i128| {
            let text = match &node.value {
                Json::Number(text) | Json::String(text) => text,
                _ => return Err(wrong()),
            };
            let value = integer(text).ok_or_else(wrong)?;
            if value < low || value > high {
                let text = format!("{value} is out of range for {}", scalar(kind));
                return Err(self.fail(node, text));
            }
            Ok(value)
        };
        let float = || match &node.value {
            Json::Number(text) => text.parse::<f64>().ok().filter(|value| value.is_finite()),
            Json::String(text) => match text.as_str() {
                "NaN" => Some(f64::NAN),
                "Infinity" => Some(f64::INFINITY),
                "-Infinity" => Some(f64::NEG_INFINITY),
                text => text.parse::<f64>().ok().filter(|value| value.is_finite()),
            },
            _ => None,
        };
        // The range was checked above, so the casts below lose nothing.
        Ok(match kind {
            Kind::Bool => match node.value {
                Json::Bool(value) => Value::Bool(value),
                _ => return Err(wrong()),
            },
            Kind::String => match &node.value {
                Json::String(text) => Value::String(text.clone()),
                _ => return Err(wrong()),
            },
            Kind::Bytes => Value::Bytes(self.bytes(node).ok_or_else(|| {
                let text = format!(
                    "`{}` is bytes: write base64 or an array of numbers from 0 to 255",
                    field.name()
                );
                self.fail(node, text)
            })?),
            Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => {
                Value::I32(number(i32::MIN.into(), i32::MAX.into())? as i32)
            }
            Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => {
                Value::I64(number(i64::MIN.into(), i64::MAX.into())? as i64)
            }
            Kind::Uint32 | Kind::Fixed32 => Value::U32(number(0, u32::MAX.into())? as u32),
            Kind::Uint64 | Kind::Fixed64 => Value::U64(number(0, u64::MAX.into())? as u64),
            Kind::Double => Value::F64(float().ok_or_else(wrong)?),
            Kind::Float => {
                let value = float().ok_or_else(wrong)?;
                if value.is_finite() && value.abs() > f64::from(f32::MAX) {
                    return Err(self.fail(node, format!("{value} is out of range for float")));
                }
                Value::F32(value as f32)
            }
            Kind::Enum(found) => Value::EnumNumber(self.enum_number(found, node)?),
            Kind::Message(inner) => Value::Message(self.message(inner, node)?),
        })
    }

    fn enum_number(&self, found: &EnumDescriptor, node: &Node) -> Result<i32, ReadError> {
        let number = match &node.value {
            Json::Null if found.full_name() == "google.protobuf.NullValue" => Some(0),
            Json::String(name) => found.get_value_by_name(name).map(|value| value.number()),
            Json::Number(text) => integer(text).and_then(|value| i32::try_from(value).ok()),
            _ => None,
        };
        number.ok_or_else(|| {
            let names: Vec<String> = found
                .values()
                .take(8)
                .map(|value| value.name().to_owned())
                .collect();
            let text = format!(
                "{} takes a name or a number, for example {}",
                found.full_name(),
                names.join(", ")
            );
            self.fail(node, text)
        })
    }

    pub(super) fn bytes(&self, node: &Node) -> Option<Bytes> {
        match &node.value {
            Json::String(text) => decode_base64(text).map(Bytes::from),
            Json::Array(items) => items
                .iter()
                .map(|item| match &item.value {
                    Json::Number(text) => integer(text).and_then(|value| u8::try_from(value).ok()),
                    _ => None,
                })
                .collect::<Option<Vec<u8>>>()
                .map(Bytes::from),
            _ => None,
        }
    }
}

/// An integer, also written like `1e3` or `2.0`.
fn integer(text: &str) -> Option<i128> {
    if let Ok(value) = text.parse() {
        return Some(value);
    }
    let value: f64 = text.parse().ok()?;
    // Beyond this a float no longer holds every unit.
    let exact = value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0;
    exact.then_some(value as i128)
}

/// Both alphabets, with or without `=`.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let config =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let text = text.replace(['-'], "+").replace(['_'], "/");
    GeneralPurpose::new(&alphabet::STANDARD, config)
        .decode(text)
        .ok()
}
