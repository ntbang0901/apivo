//! Che những ô có tên nhạy cảm trong một request hay collection dạng JSON của Postman.

use serde_json::Value;

use crate::masks::Masks;

/// Che bí mật theo tên của ô chứa nó. Phần còn nguyên {{biến}} thì để lại.
pub fn hide_credentials(value: &mut Value, masks: &Masks) {
    let field = |name: &str, text: &str| masks.field(name, text);
    match value {
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| hide_credentials(item, masks)),
        Value::Object(fields) => {
            for (key, value) in fields {
                match (key.as_str(), value) {
                    // Khóa viết cứng trong code thì không có tên nào để nhận ra mà che.
                    ("event", Value::Array(events)) => events.iter_mut().for_each(drop_source),
                    ("auth", Value::Object(auth)) => {
                        for (kind, params) in auth {
                            // Kiểu apikey để khóa trong tham số tên là "value".
                            let is_key = kind == "apikey";
                            hide_fields(params, masks, |name, text| match name {
                                "value" if is_key => masks.named("key", text),
                                "key" if is_key => masks.text(text),
                                name => masks.named(name, text),
                            });
                        }
                    }
                    ("url", Value::String(url)) => *url = masks.url(url),
                    ("url", Value::Object(url)) => {
                        if let Some(Value::String(raw)) = url.get_mut("raw") {
                            *raw = masks.url(raw);
                        }
                        url.values_mut()
                            .for_each(|part| hide_fields(part, masks, field));
                    }
                    ("raw", Value::String(raw)) => *raw = masks.body(raw),
                    ("graphql", Value::Object(graphql)) => {
                        graphql
                            .values_mut()
                            .for_each(|part| hide_fields(part, masks, field));
                    }
                    ("header" | "urlencoded" | "formdata" | "variable" | "values", pairs) => {
                        hide_fields(pairs, masks, field);
                    }
                    (_, value) => hide_credentials(value, masks),
                }
            }
        }
        _ => {}
    }
}

/// Chỉ giữ tên và kiểu của script.
fn drop_source(event: &mut Value) {
    if let Some(Value::Object(script)) = event.get_mut("script") {
        script.retain(|key, _| matches!(key.as_str(), "id" | "name" | "type"));
    }
}

/// Các ô có tên, dạng `[{"key": tên, "value": giá trị}]` hoặc `{tên: giá trị}`.
fn hide_fields(fields: &mut Value, masks: &Masks, hide: impl Fn(&str, &str) -> String) {
    let hide = |name: &str, value: &mut Value| {
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            parts => {
                *parts = masks.part(name, parts.take());
                return;
            }
        };
        let shown = hide(name, &text);
        if shown != text {
            *value = shown.into();
        }
    };
    match fields {
        Value::Array(pairs) => {
            for pair in pairs {
                let Some(name) = pair["key"].as_str().map(str::to_owned) else {
                    continue;
                };
                // Người dùng đã nói đây là bí mật thì che dù tên nó là gì.
                let name = if pair["type"] == "secret" {
                    "secret"
                } else {
                    &name
                };
                hide(name, &mut pair["value"]);
            }
        }
        Value::Object(fields) => {
            for (name, value) in fields {
                hide(name, value);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;
    use serde_json::json;

    use super::*;

    #[test]
    fn fields_are_hidden_by_name() {
        let mut value = json!({"item": [{
            "auth": {"type": "basic", "basic": [
                {"key": "username", "value": "an"}, {"key": "password", "value": "x"}
            ]},
            "header": [
                {"key": "Authorization", "value": "Bearer abc"},
                {"key": "X-Token", "value": "{{token}}"}
            ]
        }, {"auth": {"type": "apikey", "apikey": [
            {"key": "key", "value": "X-Api"}, {"key": "value", "value": "abc"}
        ]}}, {
            "auth": {"type": "basic", "basic": {"username": "an", "password": "x"}},
            "url": {"raw": "http://an:x@h/?pin=12", "auth": {"user": "an", "password": "x"}, "query": [
                {"key": "pin", "value": 12}
            ]},
            "graphql": {"query": "q", "variables": {"password": "x", "n": 1}},
            "values": [
                {"key": "tên lạ", "value": 12, "type": "secret"},
                {"key": "user", "value": {"name": "an", "more": [{"password": "x", "pin": 12}]}},
                {"key": "tokens", "value": {"a": "x", "b": ["y"]}}
            ]
        }, {"auth": {"type": "oauth2", "oauth2": [{"key": "tokenRequestParams", "value": [
            {"key": "client_secret", "value": "x", "enabled": true}, {"key": "audience", "value": "y"}
        ]}]}}]});
        hide_credentials(&mut value, &Masks::new(Redactor::new()));
        assert_eq!(
            value,
            json!({"item": [{
                "auth": {"type": "basic", "basic": [
                    {"key": "username", "value": "an"}, {"key": "password", "value": "****"}
                ]},
                "header": [
                    {"key": "Authorization", "value": "Bearer ****"},
                    {"key": "X-Token", "value": "{{token}}"}
                ]
            }, {"auth": {"type": "apikey", "apikey": [
                {"key": "key", "value": "X-Api"}, {"key": "value", "value": "****"}
            ]}}, {
                "auth": {"type": "basic", "basic": {"username": "an", "password": "****"}},
                "url": {"raw": "http://an:****@h/?pin=****", "auth": {"user": "an", "password": "****"}, "query": [
                    {"key": "pin", "value": "****"}
                ]},
                "graphql": {"query": "q", "variables": {"password": "****", "n": 1}},
                "values": [
                    {"key": "tên lạ", "value": "****", "type": "secret"},
                    {"key": "user", "value": {"name": "an", "more": [{"password": "****", "pin": "****"}]}},
                    {"key": "tokens", "value": {"a": "****", "b": ["****"]}}
                ]
            }, {"auth": {"type": "oauth2", "oauth2": [{"key": "tokenRequestParams", "value": [
                {"key": "client_secret", "value": "****", "enabled": true}, {"key": "audience", "value": "y"}
            ]}]}}]})
        );
    }
}
