use std::collections::{HashMap, HashSet};

use s1post_core::{Scopes, value_to_text};
use s1post_model::{Lookup, RequestDef, variable_names};
use serde_json::Value;

/// Biến môi trường của hệ điều hành dùng dạng `{{env:TÊN}}`.
const ENV_PREFIX: &str = "env:";

/// Tra biến cho một request: các phạm vi của Postman, rồi tới `env:` và biến động.
pub(crate) struct Variables<'a> {
    pub scopes: &'a Scopes,
    pub environment: &'a HashMap<String, String>,
}

impl Lookup for Variables<'_> {
    fn get(&self, name: &str) -> Option<String> {
        if let Some(value) = self.scopes.get(name) {
            return Some(text(value));
        }
        if let Some(name) = name.strip_prefix(ENV_PREFIX) {
            return self.environment.get(name).cloned();
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        None
    }
}

/// Giá trị của biến khi ghép vào request, giống JavaScript: mảng được nối bằng dấu phẩy, `null` ra chữ
/// "null". Riêng object ra JSON, vì "[object Object]" không dùng được vào việc gì.
pub(crate) fn text(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Array(items) if !items.iter().any(has_object) => joined(items),
        other => value_to_text(other),
    }
}

fn has_object(value: &Value) -> bool {
    match value {
        Value::Object(_) => true,
        Value::Array(items) => items.iter().any(has_object),
        _ => false,
    }
}

fn joined(items: &[Value]) -> String {
    let texts: Vec<String> = items
        .iter()
        .map(|item| match item {
            Value::Array(items) => joined(items),
            other => value_to_text(other),
        })
        .collect();
    texts.join(",")
}

/// Giữ lại những tên còn nằm trong phần thật sự được gửi.
pub(crate) fn missing_in_use(
    resolved: &RequestDef,
    sends_body: bool,
    mut missing: Vec<String>,
) -> Vec<String> {
    if missing.is_empty() {
        return missing;
    }
    let sent = only_sent(resolved, sends_body).to_value();
    let mut used = HashSet::new();
    collect_names(&sent, &mut used);
    missing.retain(|name| used.contains(name.as_str()));
    missing
}

fn only_sent(def: &RequestDef, sends_body: bool) -> RequestDef {
    let mut def = def.clone();
    def.description = None;
    def.extra.clear();
    def.headers
        .retain(|header| !header.disabled && !header.key.trim().is_empty());
    def.url.query.retain(|param| !param.disabled);
    def.url.hash = None;
    def.body = def.body.filter(|body| sends_body && !body.disabled);
    if let Some(body) = &mut def.body {
        body.urlencoded.retain(|param| !param.disabled);
        body.formdata.retain(|part| !part.disabled);
    }
    def
}

fn collect_names<'a>(value: &'a Value, found: &mut HashSet<&'a str>) {
    match value {
        Value::String(text) => found.extend(variable_names(text)),
        Value::Array(items) => items.iter().for_each(|item| collect_names(item, found)),
        Value::Object(map) => map.iter().for_each(|(key, value)| {
            found.extend(variable_names(key));
            collect_names(value, found);
        }),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn values_become_text_like_in_javascript() {
        for (value, shown) in [
            (json!("x"), "x"),
            (json!(1.0), "1"),
            (json!(false), "false"),
            (json!(null), "null"),
            (json!([]), ""),
            (json!([1, 2.5, -3]), "1,2.5,-3"),
            (json!(["a b", "c,d", ""]), "a b,c,d,"),
            (json!([1, [2, [3, null]], true]), "1,2,3,,true"),
        ] {
            assert_eq!(text(&value), shown);
        }
    }

    #[test]
    fn objects_become_json_even_inside_an_array() {
        for value in [json!({"b": 1, "a": [2]}), json!([[{"a": 1}], 2])] {
            assert_eq!(text(&value), value.to_string());
        }
    }
}
