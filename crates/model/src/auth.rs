use s1post_core::Auth;
use serde_json::{Map, Value, json};

use crate::{
    Extra,
    json::{keep_rest, scalar},
};

/// Đọc auth dạng mảng `{key, value}` của v2.1 và dạng object của v2.0.
///
/// Phần còn thừa vào `extra["auth"]`: khóa lạ, và tham số của các kiểu khác mà app Postman giữ lại
/// khi người dùng đổi kiểu. Thiếu `type` thì coi như không có auth, nhưng vẫn giữ nguyên JSON.
pub(crate) fn read(value: &Value, extra: &mut Extra) -> Option<Auth> {
    let map = match value {
        Value::Null => return None,
        Value::Object(map) => map,
        other => {
            extra.insert("auth".into(), other.clone());
            return None;
        }
    };
    let Some(kind) = map.get("type").and_then(scalar) else {
        extra.insert("auth".into(), value.clone());
        return None;
    };
    let mut auth = Auth::new(kind);
    let mut rest = Map::new();
    for (key, value) in map {
        match value {
            _ if key == "type" => {}
            Value::Null if *key == auth.kind => {}
            Value::Object(params) if *key == auth.kind => auth.params = params.clone(),
            Value::Array(params) if *key == auth.kind => {
                let (params, rests) = params_from_list(params);
                auth.params = params;
                if !rests.is_empty() {
                    rest.insert(key.clone(), Value::Array(rests));
                }
            }
            _ => {
                rest.insert(key.clone(), value.clone());
            }
        }
    }
    keep_rest(extra, "auth", rest);
    Some(auth)
}

fn params_from_list(list: &[Value]) -> (Map<String, Value>, Vec<Value>) {
    let mut params = Map::new();
    let mut rests = vec![];
    for item in list.iter().filter_map(Value::as_object) {
        let Some(name) = item.get("key").and_then(scalar) else {
            continue;
        };
        let mut rest = item.clone();
        for known in ["key", "value", "type"] {
            rest.shift_remove(known);
        }
        if !rest.is_empty() {
            rest.insert("key".into(), json!(name));
            rests.push(Value::Object(rest));
        }
        params.insert(name, item.get("value").cloned().unwrap_or_default());
    }
    (params, rests)
}

pub(crate) fn write(auth: &Auth) -> Value {
    let params: Vec<_> = auth
        .params
        .iter()
        .map(|(key, value)| {
            let kind = match value {
                Value::String(_) => "string",
                Value::Bool(_) => "boolean",
                _ => "any",
            };
            json!({ "key": key, "value": value, "type": kind })
        })
        .collect();
    let mut map = Map::new();
    map.insert("type".into(), auth.kind.clone().into());
    if !params.is_empty() {
        map.insert(auth.kind.clone(), params.into());
    }
    Value::Object(map)
}
