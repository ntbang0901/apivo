use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::number::{json_text, number_to_text};

/// Một biến. `disabled` là biến bị bỏ dấu chọn: vẫn nằm trong file nhưng không dùng tới.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    pub key: String,
    #[serde(default)]
    pub value: Value,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// Các khóa khác trong file, ví dụ `description`. Giữ lại để khi ghi ra người dùng không mất gì.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Variable {
    pub fn new(key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            kind: None,
            disabled: false,
            extra: Map::new(),
        }
    }
}

/// Một phạm vi biến: environment, globals, biến của collection…
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub values: Vec<Variable>,
    /// Như `Variable::extra`.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Scope {
    /// Trùng khóa thì lấy biến đang bật nằm cuối cùng, giống Postman.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.find(key).map(|variable| &variable.value)
    }

    /// Như `get`, kèm cho biết biến có được giữ bí mật không.
    pub fn find(&self, key: &str) -> Option<&Variable> {
        self.active(key).map(|at| &self.values[at])
    }

    /// Sửa đúng biến mà `get` đang đọc. Không có biến nào đang bật thì thêm mới.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Value>) {
        let key = key.into();
        match self.active(&key) {
            Some(at) => self.values[at].value = value.into(),
            None => self.values.push(Variable::new(key, value)),
        }
    }

    fn active(&self, key: &str) -> Option<usize> {
        self.values
            .iter()
            .rposition(|variable| variable.key == key && !variable.disabled)
    }
}

impl<K: Into<String>, V: Into<Value>> FromIterator<(K, V)> for Scope {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(items: I) -> Self {
        Self {
            values: items
                .into_iter()
                .map(|(k, v)| Variable::new(k, v))
                .collect(),
            ..Self::default()
        }
    }
}

/// Các phạm vi biến của một lần chạy, xếp theo thứ tự ưu tiên giảm dần.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scopes {
    #[serde(default)]
    pub local: Scope,
    /// Dòng dữ liệu của vòng lặp hiện tại.
    #[serde(default)]
    pub data: Scope,
    #[serde(default)]
    pub environment: Scope,
    #[serde(default)]
    pub collection: Scope,
    #[serde(default)]
    pub globals: Scope,
}

impl Scopes {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.find(key).map(|variable| &variable.value)
    }

    pub fn find(&self, key: &str) -> Option<&Variable> {
        [
            &self.local,
            &self.data,
            &self.environment,
            &self.collection,
            &self.globals,
        ]
        .into_iter()
        .find_map(|scope| scope.find(key))
    }
}

/// Đổi một giá trị JSON thành chữ: `null` thành chuỗi rỗng, object và mảng thành JSON.
pub fn value_to_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        Value::Number(number) => number_to_text(number),
        other => json_text(other),
    }
}

/// Giá trị của biến khi ghép vào request, giống JavaScript: mảng được nối bằng dấu phẩy, `null` ra chữ
/// "null". Riêng object ra JSON, vì "[object Object]" không dùng được vào việc gì.
pub fn value_in_request(value: &Value) -> String {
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn last_enabled_duplicate_wins() {
        let mut scope: Scope = [("a", "1"), ("a", "2"), ("a", "3")].into_iter().collect();
        scope.values[2].disabled = true;
        assert_eq!(scope.get("a"), Some(&json!("2")));
    }

    #[test]
    fn set_updates_the_variable_that_get_reads() {
        let mut scope: Scope = [("a", "1"), ("a", "2")].into_iter().collect();
        scope.set("a", 9);
        assert_eq!(scope.get("a"), Some(&json!(9)));
        assert_eq!(scope.values.len(), 2);
    }

    #[test]
    fn set_adds_a_variable_when_the_only_match_is_disabled() {
        let mut scope: Scope = [("a", "1")].into_iter().collect();
        scope.values[0].disabled = true;
        scope.set("a", "2");
        assert_eq!(scope.values.len(), 2);
        assert_eq!(scope.get("a"), Some(&json!("2")));
    }

    #[test]
    fn precedence_runs_from_local_down_to_globals() {
        let one = |value: &str| [("k", value)].into_iter().collect::<Scope>();
        let mut scopes = Scopes {
            local: one("local"),
            data: one("data"),
            environment: one("environment"),
            collection: one("collection"),
            globals: one("globals"),
        };
        let mut seen = vec![];
        for _ in 0..5 {
            seen.push(value_to_text(scopes.get("k").unwrap()));
            let slots = [
                &mut scopes.local,
                &mut scopes.data,
                &mut scopes.environment,
                &mut scopes.collection,
                &mut scopes.globals,
            ];
            slots
                .into_iter()
                .find(|scope| !scope.values.is_empty())
                .unwrap()
                .values
                .clear();
        }
        assert_eq!(
            seen,
            ["local", "data", "environment", "collection", "globals"]
        );
        assert_eq!(scopes.get("k"), None);
    }

    #[test]
    fn json_keeps_the_postman_shape_and_every_unknown_key() {
        let source = json!({"id": "e", "color": "red", "values": [
            {"key": "a", "value": 1, "type": "any", "description": "mô tả"},
            {"key": "b", "value": null, "disabled": true}
        ]});
        let scope: Scope = serde_json::from_value(source.clone()).unwrap();
        assert_eq!(scope.values[0].kind.as_deref(), Some("any"));
        assert_eq!(scope.values[0].extra["description"], "mô tả");
        assert!(scope.values[1].extra.is_empty());
        assert_eq!(serde_json::to_value(&scope).unwrap(), source);
    }

    #[test]
    fn text_form_of_every_kind_of_value() {
        assert_eq!(value_to_text(&json!("x")), "x");
        assert_eq!(value_to_text(&json!(1.5)), "1.5");
        assert_eq!(value_to_text(&json!(true)), "true");
        assert_eq!(value_to_text(&json!(null)), "");
        assert_eq!(value_to_text(&json!({"a": [1]})), r#"{"a":[1]}"#);
        // Script ký bằng JSON.stringify nên số bên trong cũng phải viết như JavaScript.
        let numbers = json!({"a": [1.0, 0.000_001, 1e20, 9_007_199_254_740_993_u64]});
        assert_eq!(
            value_to_text(&numbers),
            r#"{"a":[1,0.000001,100000000000000000000,9007199254740993]}"#
        );
    }

    #[test]
    fn numbers_read_like_javascript_but_long_ids_keep_every_digit() {
        assert_eq!(value_to_text(&json!(1.0)), "1");
        assert_eq!(value_to_text(&json!(0.0000015)), "0.0000015");
        assert_eq!(value_to_text(&json!(1e21)), "1e+21");
        let id = 9_007_199_254_740_993_u64;
        assert_eq!(value_to_text(&json!(id)), id.to_string());
        assert_eq!(value_to_text(&json!(u64::MAX)), u64::MAX.to_string());
    }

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
            assert_eq!(value_in_request(&value), shown);
        }
    }

    #[test]
    fn objects_become_json_even_inside_an_array() {
        for value in [json!({"b": 1, "a": [2]}), json!([[{"a": 1}], 2])] {
            assert_eq!(value_in_request(&value), value.to_string());
        }
    }
}
