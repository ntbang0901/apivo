use std::time::{Duration, SystemTime};

use s1post_core::{Scope, Variable};
use serde_json::{Map, Value, json};

use crate::{
    ModelError,
    json::{self, merge, put, scalar, variables},
    text::decode,
};

/// App Postman ghi kiểu này cho biến thường, nên coi như không có kiểu.
const DEFAULT_KIND: &str = "default";

/// Các khóa ở đầu file mà `scope_to_value` tự ghi lại.
const HEAD_KEYS: [&str; 6] = [
    "id",
    "name",
    "values",
    "_postman_variable_scope",
    "_postman_exported_at",
    "_postman_exported_using",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeFile {
    Environment,
    Globals,
}

/// Đọc file environment hoặc globals: bản xuất từ app, dạng bọc của Postman API, mảng trần đời cũ,
/// và object `{"tên": "giá trị"}`.
pub fn parse_scope(text: &[u8]) -> Result<Scope, ModelError> {
    let text = decode(text)?;
    if text.trim().is_empty() {
        return Err(ModelError::Shape("file environment trống".into()));
    }
    let value: Value = json::parse(&text)?;
    let map = match &value {
        Value::Array(_) => return Ok(from_list(&value, &Map::new())),
        Value::Object(map) => map,
        _ => {
            return Err(ModelError::Shape(
                "file không phải environment hay globals: cần một object hoặc một mảng".into(),
            ));
        }
    };
    let export = ["environment", "globals"]
        .iter()
        .filter_map(|key| map.get(*key)?.as_object())
        .find(|inner| is_export(inner))
        .unwrap_or(map);
    if is_export(export) {
        return Ok(from_list(
            export.get("values").unwrap_or(&Value::Null),
            export,
        ));
    }
    if map.get("info").is_some_and(Value::is_object) && map.contains_key("item") {
        return Err(ModelError::Shape(
            "đây là collection, không phải environment".into(),
        ));
    }
    Ok(from_list(&value, &Map::new()))
}

/// File của Postman có thể thiếu `values` hoặc ghi nó thành object. Khi đó nhận ra nhờ `name` và nhờ
/// không có khóa nào khác, vì `{"tên": "giá trị"}` cũng là một dạng file được nhận.
fn is_export(map: &Map<String, Value>) -> bool {
    map.get("values").is_some_and(Value::is_array)
        || map.contains_key("_postman_variable_scope")
        || (map.contains_key("name") && map.keys().all(|key| HEAD_KEYS.contains(&key.as_str())))
}

fn from_list(values: &Value, head: &Map<String, Value>) -> Scope {
    let mut extra = head.clone();
    extra.retain(|key, _| !HEAD_KEYS.contains(&key.as_str()));
    let mut scope = Scope {
        id: head.get("id").and_then(scalar),
        name: head.get("name").and_then(scalar),
        values: variables(values).unwrap_or_default(),
        extra,
    };
    for variable in &mut scope.values {
        // Environment dùng `enabled`, còn collection dùng `disabled`.
        let enabled = variable.extra.shift_remove("enabled");
        variable.disabled |= enabled == Some(json!(false));
        variable.kind.take_if(|kind| kind == DEFAULT_KIND);
    }
    scope
}

/// Ghi environment hoặc globals ra dạng Postman nhập lại được.
pub fn scope_to_value(scope: &Scope, kind: ScopeFile, exported_at: SystemTime) -> Value {
    let (tag, default_name) = match kind {
        ScopeFile::Environment => ("environment", "Environment"),
        ScopeFile::Globals => ("globals", "Globals"),
    };
    let variable = |variable: &Variable| {
        let kind = variable.kind.as_deref().unwrap_or(DEFAULT_KIND);
        let mut map = Map::new();
        put(&mut map, "key", Some(variable.key.as_str()));
        put(&mut map, "value", Some(variable.value.clone()));
        put(&mut map, "type", Some(kind));
        put(&mut map, "enabled", Some(!variable.disabled));
        merge(&mut map, &variable.extra);
        Value::Object(map)
    };
    let mut map = Map::new();
    if let Some(id) = &scope.id {
        map.insert("id".into(), json!(id));
    }
    map.insert(
        "name".into(),
        json!(scope.name.as_deref().unwrap_or(default_name)),
    );
    map.insert("values".into(), scope.values.iter().map(variable).collect());
    merge(&mut map, &scope.extra);
    map.insert("_postman_variable_scope".into(), json!(tag));
    map.insert("_postman_exported_at".into(), json!(iso_time(exported_at)));
    let version = concat!("s1post/", env!("CARGO_PKG_VERSION"));
    map.insert("_postman_exported_using".into(), json!(version));
    Value::Object(map)
}

/// Giờ UTC dạng `2026-01-09T02:24:30.690Z`. Thời điểm trước 1970 được coi là 1970.
fn iso_time(at: SystemTime) -> String {
    let since = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let seconds = since.as_secs();
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);

    let is_leap = |year: u64| {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    };
    let mut day = seconds / 86_400;
    let mut year = 1970;
    loop {
        let length = if is_leap(year) { 366 } else { 365 };
        if day < length {
            break;
        }
        day -= length;
        year += 1;
    }
    let february = if is_leap(year) { 29 } else { 28 };
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if day < length {
            break;
        }
        day -= length;
        month += 1;
    }
    let millis = since.subsec_millis();
    format!(
        "{year:04}-{month:02}-{:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z",
        day + 1
    )
}
