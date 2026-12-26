use serde_json::{Map, Value, json};

use crate::{
    Extra, Lookup, Param,
    json::{merge, optional_text, put, scalar, truthy},
    substitute,
};

#[derive(Clone, Debug, PartialEq)]
pub enum FormContent {
    Text(String),
    /// Danh sách đường dẫn, rỗng khi người dùng chưa chọn file.
    Files(Vec<String>),
    /// Nội dung file ở dạng base64, ghi thẳng trong collection.
    Inline(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormPart {
    pub key: String,
    pub content: FormContent,
    pub content_type: Option<String>,
    pub file_name: Option<String>,
    pub disabled: bool,
    pub extra: Extra,
}

impl FormPart {
    fn text(key: String, value: String) -> Self {
        Self {
            key,
            content: FormContent::Text(value),
            content_type: None,
            file_name: None,
            disabled: false,
            extra: Extra::new(),
        }
    }

    fn from_map(map: &Map<String, Value>) -> Self {
        // Thiếu `type` mà chỉ có `src` thì vẫn là file, còn Postman gửi một ô chữ trống.
        let is_file = match map.get("type").and_then(Value::as_str) {
            Some(kind) => kind == "file",
            None => map.contains_key("src") && !map.contains_key("value"),
        };
        let mut part = Self::text(String::new(), String::new());
        if is_file {
            let src = map.get("src").filter(|src| !src.is_null());
            let inline = map.get("value").and_then(scalar);
            part.content = match (src, inline.filter(|text| !text.is_empty())) {
                (None, Some(text)) => FormContent::Inline(text),
                _ => FormContent::Files(src.map(paths).unwrap_or_default()),
            };
        }
        let is_inline = matches!(part.content, FormContent::Inline(_));
        for (key, value) in map {
            match key.as_str() {
                "key" => part.key = optional_text(value).unwrap_or_default(),
                "type" if value.is_null() || value == "text" || value == "file" => {}
                "value" if !is_file => {
                    part.content = FormContent::Text(optional_text(value).unwrap_or_default());
                }
                "src" if is_file => {}
                "value" if is_inline => {}
                "contentType" => part.content_type = optional_text(value),
                "fileName" => part.file_name = optional_text(value),
                "disabled" => part.disabled = truthy(value),
                _ => {
                    part.extra.insert(key.clone(), value.clone());
                }
            }
        }
        part
    }

    /// `None` khi giá trị không phải là danh sách phần form.
    pub(crate) fn list(value: &Value) -> Option<Vec<Self>> {
        match value {
            Value::Array(items) => Some(
                items
                    .iter()
                    .filter_map(Value::as_object)
                    .map(Self::from_map)
                    .collect(),
            ),
            Value::Object(_) => {
                let pairs = Param::list(value, |_| vec![])?;
                let part = |pair: Param| Self::text(pair.key, pair.value.unwrap_or_default());
                Some(pairs.into_iter().map(part).collect())
            }
            Value::Null => Some(vec![]),
            _ => None,
        }
    }

    pub(crate) fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "key", Some(self.key.as_str()));
        let (kind, name, content) = match &self.content {
            FormContent::Text(text) => ("text", "value", json!(text)),
            FormContent::Files(paths) => match paths.as_slice() {
                [only] => ("file", "src", json!(only)),
                _ => ("file", "src", json!(paths)),
            },
            FormContent::Inline(text) => ("file", "value", json!(text)),
        };
        put(&mut map, "type", Some(kind));
        put(&mut map, name, Some(content));
        put(&mut map, "contentType", self.content_type.as_deref());
        put(&mut map, "fileName", self.file_name.as_deref());
        put(&mut map, "disabled", self.disabled.then_some(true));
        merge(&mut map, &self.extra);
        Value::Object(map)
    }

    pub(crate) fn resolve(&self, lookup: &dyn Lookup, missing: &mut Vec<String>) -> FormPart {
        let mut ignored = vec![];
        let missing = if self.disabled { &mut ignored } else { missing };
        let mut fill = |text: &String| substitute(text, lookup, missing);
        FormPart {
            key: fill(&self.key),
            content: match &self.content {
                FormContent::Text(text) => FormContent::Text(fill(text)),
                FormContent::Files(paths) => {
                    FormContent::Files(paths.iter().map(&mut fill).collect())
                }
                FormContent::Inline(text) => FormContent::Inline(fill(text)),
            },
            content_type: self.content_type.as_ref().map(&mut fill),
            file_name: self.file_name.as_ref().map(&mut fill),
            ..self.clone()
        }
    }
}

fn paths(src: &Value) -> Vec<String> {
    match src {
        Value::Array(list) => list.iter().filter_map(scalar).collect(),
        other => scalar(other).into_iter().collect(),
    }
}
