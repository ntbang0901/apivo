//! Message đã giải mã thành JSON để người đọc: tên trường đúng như trong .proto, theo thứ tự khai.

use std::collections::BTreeSet;

use base64::{Engine, engine::general_purpose::STANDARD};
use prost_reflect::{
    DynamicMessage, FieldDescriptor, Kind, MapKey, MessageDescriptor, ReflectMessage, Value,
};

use crate::schema::{declared, real_oneof};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Viết cả những trường đang mang giá trị mặc định.
    pub show_defaults: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub text: String,
    /// Số của những trường có trong dữ liệu mà định nghĩa không khai, nên không nằm trong `text`.
    pub unknown: BTreeSet<u32>,
}

/// `Err` khi dữ liệu không đúng kiểu này, kèm lý do.
pub fn write(kind: &MessageDescriptor, data: &[u8], options: Options) -> Result<Written, String> {
    let message = DynamicMessage::decode(kind.clone(), data).map_err(|error| error.to_string())?;
    let mut writer = Writer {
        options,
        text: String::new(),
        depth: 0,
        unknown: BTreeSet::new(),
    };
    writer.message(&message);
    Ok(Written {
        text: writer.text,
        unknown: writer.unknown,
    })
}

/// Thay cho một tin [`write`] không đọc được: lý do, và byte thô dạng base64.
pub fn undecoded(kind: &MessageDescriptor, data: &[u8], reason: &str) -> String {
    let error = serde_json::Value::from(format!(
        "không đọc được theo kiểu {}: {reason}",
        kind.full_name()
    ));
    let bytes = serde_json::Value::from(STANDARD.encode(data));
    format!("{{\n  \"@error\": {error},\n  \"@bytes\": {bytes}\n}}")
}

struct Writer {
    options: Options,
    text: String,
    depth: usize,
    unknown: BTreeSet<u32>,
}

impl Writer {
    fn break_line(&mut self) {
        self.text.push('\n');
        for _ in 0..self.depth {
            self.text.push_str("  ");
        }
    }

    /// Một object hay mảng, mỗi phần tử một dòng.
    fn group<T>(
        &mut self,
        brackets: [char; 2],
        items: impl IntoIterator<Item = T>,
        mut each: impl FnMut(&mut Self, T),
    ) {
        self.text.push(brackets[0]);
        self.depth += 1;
        let mut count = 0;
        for item in items {
            if count > 0 {
                self.text.push(',');
            }
            self.break_line();
            each(self, item);
            count += 1;
        }
        self.depth -= 1;
        if count > 0 {
            self.break_line();
        }
        self.text.push(brackets[1]);
    }

    fn string(&mut self, value: &str) {
        self.text
            .push_str(&serde_json::Value::from(value).to_string());
    }

    fn key(&mut self, name: &str) {
        self.string(name);
        self.text.push_str(": ");
    }

    fn message(&mut self, message: &DynamicMessage) {
        let kind = message.descriptor();
        self.unknown
            .extend(message.unknown_fields().map(|field| field.number()));
        if let Some(name) = kind.full_name().strip_prefix("google.protobuf.") {
            match name {
                "Timestamp" | "Duration" | "FieldMask" => return self.known(message),
                "DoubleValue" | "FloatValue" | "Int64Value" | "UInt64Value" | "Int32Value"
                | "UInt32Value" | "BoolValue" | "StringValue" | "BytesValue" => {
                    if let Some(field) = kind.get_field(1) {
                        self.value(&field.kind(), &message.get_field(&field));
                    }
                    return;
                }
                "Struct" => {
                    let fields = kind.get_field(1);
                    let fields = fields
                        .as_ref()
                        .map(|field| (field, message.get_field(field)));
                    match fields {
                        Some((field, value)) => self.field(field, &value),
                        None => self.text.push_str("{}"),
                    }
                    return;
                }
                "ListValue" => {
                    if let Some(field) = kind.get_field(1) {
                        self.field(&field, &message.get_field(&field));
                    }
                    return;
                }
                "Value" => {
                    let set = declared(&kind).find(|field| message.has_field(field));
                    match set {
                        Some(field) => self.value(&field.kind(), &message.get_field(&field)),
                        None => self.text.push_str("null"),
                    }
                    return;
                }
                "Any" => return self.any(message),
                _ => {}
            }
        }
        let shown: Vec<FieldDescriptor> = declared(&kind)
            .filter(|field| {
                message.has_field(field)
                    || self.options.show_defaults
                        && !field.supports_presence()
                        && real_oneof(field).is_none()
            })
            .collect();
        self.group(['{', '}'], shown, |writer, field| {
            writer.key(field.name());
            writer.field(&field, &message.get_field(&field));
        });
    }

    fn field(&mut self, field: &FieldDescriptor, value: &Value) {
        match (value, field.kind()) {
            (Value::List(items), kind) => {
                self.group(['[', ']'], items, |writer, item| writer.value(&kind, item));
            }
            (Value::Map(map), Kind::Message(entry)) => {
                let kind = entry.map_entry_value_field().kind();
                let mut entries: Vec<(&MapKey, &Value)> = map.iter().collect();
                // Thứ tự trong bộ nhớ đổi mỗi lần, mà người ta so hai response với nhau.
                entries.sort_by(|one, other| order(one.0).cmp(&order(other.0)));
                self.group(['{', '}'], entries, |writer, (key, value)| {
                    writer.key(&key_text(key));
                    writer.value(&kind, value);
                });
            }
            (value, kind) => self.value(&kind, value),
        }
    }

    fn value(&mut self, kind: &Kind, value: &Value) {
        match value {
            Value::Bool(value) => self.text.push_str(&value.to_string()),
            Value::I32(value) => self.text.push_str(&value.to_string()),
            Value::U32(value) => self.text.push_str(&value.to_string()),
            // JSON số của nhiều nơi đọc không giữ được quá 2^53.
            Value::I64(value) => self.string(&value.to_string()),
            Value::U64(value) => self.string(&value.to_string()),
            Value::F32(value) => self.float(f64::from(*value), serde_json::to_string(value).ok()),
            Value::F64(value) => self.float(*value, serde_json::to_string(value).ok()),
            Value::String(value) => self.string(value),
            Value::Bytes(value) => self.string(&STANDARD.encode(value)),
            Value::EnumNumber(number) => {
                let found = kind.as_enum();
                if found.is_some_and(|found| found.full_name() == "google.protobuf.NullValue") {
                    self.text.push_str("null");
                    return;
                }
                match found.and_then(|found| found.get_value(*number)) {
                    Some(value) => self.string(value.name()),
                    None => self.text.push_str(&number.to_string()),
                }
            }
            Value::Message(message) => self.message(message),
            Value::List(items) => {
                self.group(['[', ']'], items, |writer, item| writer.value(kind, item));
            }
            Value::Map(_) => self.text.push_str("{}"),
        }
    }

    fn float(&mut self, value: f64, finite: Option<String>) {
        if value.is_nan() {
            self.string("NaN");
        } else if value.is_infinite() {
            self.string(if value > 0.0 { "Infinity" } else { "-Infinity" });
        } else {
            self.text.push_str(&finite.unwrap_or_default());
        }
    }

    fn known(&mut self, message: &DynamicMessage) {
        match serde_json::to_string(message) {
            Ok(text) => self.text.push_str(&text),
            // Giá trị ngoài tầm mà cách viết thường cho phép thì viết như một message bình thường.
            Err(_) => {
                let shown: Vec<_> = message.fields().collect();
                self.group(['{', '}'], shown, |writer, (field, value)| {
                    writer.key(field.name());
                    writer.value(&field.kind(), value);
                });
            }
        }
    }

    fn any(&mut self, message: &DynamicMessage) {
        let url = message.get_field_by_name("type_url");
        let url = url.as_deref().and_then(Value::as_str).unwrap_or_default();
        let data = message.get_field_by_name("value");
        let data = data
            .as_deref()
            .and_then(Value::as_bytes)
            .cloned()
            .unwrap_or_default();
        if url.is_empty() && data.is_empty() {
            self.text.push_str("{}");
            return;
        }
        let name = url.rsplit('/').next().unwrap_or(url);
        let pool = message.descriptor().parent_pool().clone();
        let inner = pool
            .get_message_by_name(name)
            .and_then(|kind| DynamicMessage::decode(kind, data.clone()).ok());
        self.text.push('{');
        self.depth += 1;
        self.break_line();
        self.key("@type");
        self.string(url);
        match inner {
            Some(inner) => {
                let full = inner.descriptor().full_name().to_owned();
                if full.starts_with("google.protobuf.") && full != "google.protobuf.Empty" {
                    self.text.push(',');
                    self.break_line();
                    self.key("value");
                    self.message(&inner);
                } else {
                    let start = self.text.len();
                    self.depth -= 1;
                    self.message(&inner);
                    self.depth += 1;
                    // Ghép các trường của message bên trong vào sau "@type".
                    let body = self.text.split_off(start);
                    let body = &body[1..body.len() - 1];
                    if !body.trim().is_empty() {
                        self.text.push(',');
                        self.text.push_str(body.trim_end());
                    }
                }
            }
            None => {
                self.text.push(',');
                self.break_line();
                self.key("value");
                self.string(&STANDARD.encode(&data));
            }
        }
        self.depth -= 1;
        self.break_line();
        self.text.push('}');
    }
}

/// Khóa số xếp theo số, khóa chữ theo chữ.
fn order(key: &MapKey) -> (i128, &str) {
    match key {
        MapKey::Bool(value) => (i128::from(*value), ""),
        MapKey::I32(value) => (i128::from(*value), ""),
        MapKey::I64(value) => (i128::from(*value), ""),
        MapKey::U32(value) => (i128::from(*value), ""),
        MapKey::U64(value) => (i128::from(*value), ""),
        MapKey::String(value) => (0, value),
    }
}

fn key_text(key: &MapKey) -> String {
    match key {
        MapKey::Bool(value) => value.to_string(),
        MapKey::I32(value) => value.to_string(),
        MapKey::I64(value) => value.to_string(),
        MapKey::U32(value) => value.to_string(),
        MapKey::U64(value) => value.to_string(),
        MapKey::String(value) => value.clone(),
    }
}
