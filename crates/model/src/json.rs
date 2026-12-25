//! Các hàm nhỏ để đọc và ghi JSON mà không làm mất khóa lạ.

use s1post_core::{Variable, value_to_text};
use serde_json::{Map, Value};

use crate::{Extra, ModelError};

/// Đọc chữ JSON theo cách của JavaScript, vì file do Postman và Node ghi ra.
///
/// Số được đưa về một cách ghi: `10.0` thành `10`, để ghép vào URL cho ra cùng chữ với Postman.
/// Nửa cặp mã của một emoji thành U+FFFD, đúng thứ JavaScript gửi đi.
pub(crate) fn parse(text: &str) -> Result<Value, ModelError> {
    let parsed = serde_json::from_str(text).or_else(|error| match replace_lone_surrogates(text) {
        Some(text) => serde_json::from_str(&text),
        None => Err(error),
    });
    match parsed {
        Ok(mut value) => {
            plain_numbers(&mut value);
            Ok(value)
        }
        // Thư viện không có loại lỗi riêng cho trường hợp này. File vẫn là JSON đúng.
        Err(error) if error.to_string().starts_with("recursion limit") => Err(ModelError::Shape(
            "file có folder hoặc object lồng nhau quá sâu, hơn 127 cấp".into(),
        )),
        Err(error) => Err(error.into()),
    }
}

/// `None` khi không có gì phải thay. Chữ thay vào dài bằng chữ cũ, nên vị trí lỗi vẫn đúng.
fn replace_lone_surrogates(text: &str) -> Option<String> {
    let unit = |at: usize| {
        let hex = text.get(at..at + 6)?.strip_prefix("\\u")?;
        u16::from_str_radix(hex, 16).ok()
    };
    let mut out = String::new();
    let mut copied = 0;
    let mut at = 0;
    while let Some(found) = text[at..].find('\\') {
        at += found;
        match (unit(at), unit(at + 6)) {
            (Some(0xd800..=0xdbff), Some(0xdc00..=0xdfff)) => at += 12,
            (Some(0xd800..=0xdfff), _) => {
                out.push_str(&text[copied..at]);
                out.push_str("\\ufffd");
                at += 6;
                copied = at;
            }
            // Bước qua cả ký tự sau dấu `\`, vì đó có thể là một dấu `\` khác.
            _ => at += 1 + text[at + 1..].chars().next().map_or(0, char::len_utf8),
        }
    }
    (copied > 0).then(|| out + &text[copied..])
}

fn plain_numbers(value: &mut Value) {
    match value {
        Value::Number(number) if number.is_f64() => {
            if let Some(whole) = number.as_f64().and_then(whole) {
                *number = whole.into();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(plain_numbers),
        Value::Object(map) => map.values_mut().for_each(plain_numbers),
        _ => {}
    }
}

/// Số thực không có phần lẻ thành số nguyên, khi vừa.
pub(crate) fn whole(number: f64) -> Option<i64> {
    (number.fract() == 0.0 && number.abs() < i64::MAX as f64).then_some(number as i64)
}

/// Chữ, số và true/false đọc được thành chữ. Object, mảng và null thì không.
pub(crate) fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) => Some(value_to_text(value)),
        _ => None,
    }
}

/// Giá trị có thể thiếu: null là không có, object và mảng thành JSON.
pub(crate) fn optional_text(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| value_to_text(value))
}

/// Đúng sai theo cách của JavaScript, vì có file ghi `"disabled": "true"` hay `1`.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub(crate) fn put<T: Into<Value>>(map: &mut Map<String, Value>, key: &str, value: Option<T>) {
    if let Some(value) = value {
        map.insert(key.to_owned(), value.into());
    }
}

pub(crate) fn put_list(map: &mut Map<String, Value>, key: &str, list: Vec<Value>) {
    if !list.is_empty() {
        map.insert(key.to_owned(), Value::Array(list));
    }
}

/// Cất phần còn thừa của một object con vào `extra`, dưới tên khóa của object đó.
pub(crate) fn keep_rest(extra: &mut Extra, key: &str, rest: Map<String, Value>) {
    if !rest.is_empty() {
        extra.insert(key.to_owned(), Value::Object(rest));
    }
}

/// Trộn khóa lạ trở lại. Khóa đã có trong `target` luôn thắng.
pub(crate) fn merge(target: &mut Map<String, Value>, extra: &Extra) {
    for (key, value) in extra {
        match (target.get_mut(key), value) {
            (None, _) => {
                target.insert(key.clone(), value.clone());
            }
            (Some(Value::Object(inner)), Value::Object(rest)) => merge(inner, rest),
            (Some(Value::Array(list)), Value::Array(rest)) => merge_by_key(list, rest),
            _ => {}
        }
    }
}

/// Phần thừa của danh sách được tìm chỗ theo `key`, vì script có thể đã thêm bớt phần tử.
fn merge_by_key(list: &mut [Value], rest: &[Value]) {
    let mut used = vec![false; list.len()];
    for rest in rest.iter().filter_map(Value::as_object) {
        let at = (0..list.len()).find(|&at| !used[at] && list[at].get("key") == rest.get("key"));
        if let Some((at, inner)) = at.and_then(|at| Some((at, list[at].as_object_mut()?))) {
            used[at] = true;
            merge(inner, rest);
        }
    }
}

/// Đọc danh sách biến. `None` khi giá trị không phải là danh sách biến.
pub(crate) fn variables(value: &Value) -> Option<Vec<Variable>> {
    match value {
        Value::Null => Some(vec![]),
        Value::Array(items) => {
            let items = items.iter().filter_map(Value::as_object);
            Some(items.map(variable).collect())
        }
        Value::Object(map) => {
            let from_pair = |(key, value): (&String, &Value)| Variable::new(key, value.clone());
            Some(map.iter().map(from_pair).collect())
        }
        _ => None,
    }
}

fn variable(item: &Map<String, Value>) -> Variable {
    // File cũ ghi tên biến ở `id`.
    let key = ["key", "id"].iter().find_map(|k| scalar(item.get(*k)?));
    // Thiếu `value` thì ghép vào request ra chuỗi rỗng, còn `null` ra chữ "null".
    let mut variable = Variable::new(key.unwrap_or_default(), "");
    for (key, value) in item {
        match key.as_str() {
            "key" => {}
            "value" => variable.value = value.clone(),
            "type" => variable.kind = scalar(value),
            "disabled" => variable.disabled = truthy(value),
            _ => {
                variable.extra.insert(key.clone(), value.clone());
            }
        }
    }
    variable
}

pub(crate) fn write_variables(map: &mut Map<String, Value>, variables: &[Variable]) {
    let one = |variable: &Variable| {
        let mut map = Map::new();
        put(&mut map, "key", Some(variable.key.as_str()));
        put(&mut map, "value", Some(variable.value.clone()));
        put(&mut map, "type", variable.kind.as_deref());
        put(&mut map, "disabled", variable.disabled.then_some(true));
        merge(&mut map, &variable.extra);
        Value::Object(map)
    };
    put_list(map, "variable", variables.iter().map(one).collect());
}
