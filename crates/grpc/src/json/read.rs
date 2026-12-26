//! JSON người dùng viết thành message.

use std::collections::HashMap;

use base64::{
    Engine, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use bytes::Bytes;
use prost::Message;
use prost_reflect::{
    DynamicMessage, EnumDescriptor, FieldDescriptor, Kind, MapKey, MessageDescriptor, Value,
};

use super::{
    ReadError,
    parse::{self, Json, Node, error},
};
use crate::schema::{declared, real_oneof, scalar};

/// Byte đã mã hóa của message `text` viết theo kiểu `kind`. Trống là message rỗng.
pub fn read(kind: &MessageDescriptor, text: &str) -> Result<Vec<u8>, ReadError> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let node = parse::parse(text)?;
    Ok(Reader { text }.message(kind, &node)?.encode_to_vec())
}

struct Reader<'a> {
    text: &'a str,
}

impl Reader<'_> {
    fn fail(&self, node: &Node, message: impl Into<String>) -> ReadError {
        error(self.text, node.at, message)
    }

    fn message(&self, kind: &MessageDescriptor, node: &Node) -> Result<DynamicMessage, ReadError> {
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
            return Err(self.fail(node, format!("chỗ này cần một object {}", kind.full_name())));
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
                let text = format!("không có trường `{key}` trong {}", kind.full_name());
                error(self.text, *at, text)
            })?;
            if written.contains(&field.number()) {
                return Err(error(
                    self.text,
                    *at,
                    format!("trường `{}` bị viết hai lần", field.name()),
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
                        "`{}` và `{other}` cùng thuộc `{}`, chỉ được đặt một",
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
                return Err(self.fail(node, "map không đọc được"));
            };
            let Json::Object(entries) = &node.value else {
                return Err(self.fail(node, format!("`{}` là map, cần một object", field.name())));
            };
            let key_field = entry.map_entry_key_field();
            let value_field = entry.map_entry_value_field();
            let mut map = HashMap::new();
            for (at, key, value) in entries {
                let key = map_key(&key_field.kind(), key).ok_or_else(|| {
                    let kind = scalar(&key_field.kind());
                    error(self.text, *at, format!("khóa `{key}` không phải {kind}"))
                })?;
                let value = self.single(&value_field, &value_field.kind(), value)?;
                if map.insert(key, value).is_some() {
                    return Err(error(self.text, *at, "khóa của map bị lặp"));
                }
            }
            return Ok(Value::Map(map));
        }
        if field.is_list() {
            let Json::Array(items) = &node.value else {
                return Err(self.fail(node, format!("`{}` lặp được, cần một mảng", field.name())));
            };
            let items = items
                .iter()
                .map(|item| self.single(field, &field.kind(), item))
                .collect::<Result<_, _>>()?;
            return Ok(Value::List(items));
        }
        self.single(field, &field.kind(), node)
    }

    /// Một giá trị, không tính lặp hay map.
    fn single(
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
            self.fail(
                node,
                format!("`{}` cần giá trị kiểu {wanted}", field.name()),
            )
        };
        let number = |low: i128, high: i128| {
            let text = match &node.value {
                Json::Number(text) | Json::String(text) => text,
                _ => return Err(wrong()),
            };
            let value = integer(text).ok_or_else(wrong)?;
            if value < low || value > high {
                let text = format!("{value} vượt quá tầm của {}", scalar(kind));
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
        // Đã kiểm tầm ở trên nên các phép ép dưới đây không cắt mất gì.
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
                    "`{}` là bytes: viết base64 hoặc mảng số từ 0 tới 255",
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
                    return Err(self.fail(node, format!("{value} vượt quá tầm của float")));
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
                "{} nhận tên hoặc số, ví dụ {}",
                found.full_name(),
                names.join(", ")
            );
            self.fail(node, text)
        })
    }

    fn bytes(&self, node: &Node) -> Option<Bytes> {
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

    /// Kiểu có cách viết riêng mà thư viện đã làm đúng.
    fn known(&self, kind: &MessageDescriptor, node: &Node) -> Result<DynamicMessage, ReadError> {
        DynamicMessage::deserialize(kind.clone(), node.plain()).map_err(|_| {
            let form = match kind.name() {
                "Timestamp" => "giờ dạng 2026-01-31T08:00:00Z",
                "Duration" => "khoảng thời gian dạng 1.5s",
                "FieldMask" => "danh sách tên trường cách nhau bởi dấu phẩy",
                "ListValue" => "một mảng",
                "Struct" => "một object",
                _ => "một giá trị JSON",
            };
            self.fail(node, format!("chỗ này cần {form}"))
        })
    }

    fn any(&self, kind: &MessageDescriptor, node: &Node) -> Result<DynamicMessage, ReadError> {
        let mut any = DynamicMessage::new(kind.clone());
        let Json::Object(entries) = &node.value else {
            return Err(self.fail(node, "Any cần một object có \"@type\""));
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
            return Err(self.fail(node, "Any cần \"@type\" là tên kiểu"));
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
            // Kiểu lạ thì chỉ nhận đúng dạng app in ra: byte thô.
            None => {
                let data = match value {
                    Some((_, _, value)) if rest.len() == 1 => self.bytes(value),
                    _ => None,
                };
                data.ok_or_else(|| {
                    self.fail(node, format!("kiểu {name} không có trong định nghĩa"))
                })?
                .to_vec()
            }
        };
        any.set_field_by_name("type_url", Value::String(url.clone()));
        any.set_field_by_name("value", Value::Bytes(data.into()));
        Ok(any)
    }
}

/// Tên trong .proto trước, rồi tới tên `lowerCamelCase`.
fn find(kind: &MessageDescriptor, key: &str) -> Option<FieldDescriptor> {
    kind.get_field_by_name(key)
        .or_else(|| declared(kind).find(|field| field.json_name() == key))
}

/// `null` thường là "để mặc định", trừ hai kiểu mà chính `null` là một giá trị.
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

/// Số nguyên, kể cả viết như `1e3` hay `2.0`.
fn integer(text: &str) -> Option<i128> {
    if let Ok(value) = text.parse() {
        return Some(value);
    }
    let value: f64 = text.parse().ok()?;
    // Lớn hơn thì số thực không còn giữ được từng đơn vị.
    let exact = value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0;
    exact.then_some(value as i128)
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

/// Cả hai bảng chữ, có hay không dấu `=`.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let config =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let text = text.replace(['-'], "+").replace(['_'], "/");
    GeneralPurpose::new(&alphabet::STANDARD, config)
        .decode(text)
        .ok()
}
