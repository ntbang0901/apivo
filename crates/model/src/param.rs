use serde_json::{Map, Value};

use crate::{
    Extra, Lookup,
    json::{merge, optional_text, put, truthy},
    substitute,
    text::is_space,
};

/// Một dòng header, query hoặc urlencoded. `value` là `None` khi chỉ có khóa, ví dụ `?a`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Param {
    pub key: String,
    pub value: Option<String>,
    pub disabled: bool,
    pub extra: Extra,
}

impl Param {
    fn new(key: impl Into<String>, value: Option<String>) -> Self {
        Self {
            key: key.into(),
            value,
            ..Self::default()
        }
    }

    fn from_map(map: &Map<String, Value>) -> Self {
        let mut param = Self::default();
        for (key, value) in map {
            match key.as_str() {
                "key" => param.key = optional_text(value).unwrap_or_default(),
                "value" => param.value = optional_text(value),
                "disabled" => param.disabled = truthy(value),
                _ => {
                    param.extra.insert(key.clone(), value.clone());
                }
            }
        }
        param
    }

    /// Đọc một danh sách ở mọi dạng: mảng, object `{khóa: giá trị}`, null, hoặc chuỗi thì để
    /// `from_text` tách. `None` khi không phải các dạng đó.
    pub(crate) fn list(value: &Value, from_text: fn(&str) -> Vec<Param>) -> Option<Vec<Param>> {
        Some(match value {
            Value::Null => vec![],
            Value::String(text) => from_text(text),
            Value::Object(map) => map
                .iter()
                .map(|(key, value)| Param::new(key, optional_text(value)))
                .collect(),
            Value::Array(items) => items
                .iter()
                .flat_map(|item| match item {
                    Value::Object(map) => vec![Param::from_map(map)],
                    Value::String(text) => from_text(text),
                    _ => vec![],
                })
                .collect(),
            _ => return None,
        })
    }

    pub(crate) fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "key", Some(self.key.as_str()));
        map.insert("value".into(), self.value.as_deref().into());
        put(&mut map, "disabled", self.disabled.then_some(true));
        merge(&mut map, &self.extra);
        Value::Object(map)
    }

    /// Dòng bị tắt vẫn được thay biến, nhưng biến thiếu ở đó không đáng báo cho người dùng.
    pub(crate) fn resolve(&self, lookup: &dyn Lookup, missing: &mut Vec<String>) -> Param {
        let mut ignored = vec![];
        let missing = if self.disabled { &mut ignored } else { missing };
        Param {
            key: substitute(&self.key, lookup, missing),
            value: self
                .value
                .as_ref()
                .map(|value| substitute(value, lookup, missing)),
            ..self.clone()
        }
    }
}

/// `a=1&b` thành các dòng. Mẩu rỗng giữa hai dấu `&` cũng là một dòng, để ghép lại không đổi.
pub(crate) fn parse_query(text: &str) -> Vec<Param> {
    substitute::split_outside(text, '&')
        .into_iter()
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => Param::new(key, Some(value.to_owned())),
            None => Param::new(pair, None),
        })
        .collect()
}

/// Header viết liền trong một chuỗi, mỗi dòng một header. Dòng không có tên thì bỏ, như Postman.
pub(crate) fn parse_headers(text: &str) -> Vec<Param> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim_matches(is_space), value.trim_matches(is_space)))
        .filter(|(key, _)| !key.is_empty())
        .map(|(key, value)| Param::new(key, Some(value.to_owned())))
        .collect()
}
