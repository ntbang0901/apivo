use s1post_core::value_to_text;
use serde_json::{Map, Value, json};

use super::{BodyDef, BodyMode, FileSource, FormPart, GraphQl};
use crate::{
    Param,
    json::{keep_rest, merge, optional_text, put, put_list, scalar, truthy},
    param::parse_query,
};

/// Với URL thì dấu `?` cuối cùng vẫn là một dòng trống, còn body trống thì không có dòng nào.
fn parse_pairs(text: &str) -> Vec<Param> {
    if text.is_empty() {
        return vec![];
    }
    parse_query(text)
}

impl BodyDef {
    /// `None` khi `value` không phải là một body.
    pub(crate) fn from_value(value: &Value) -> Option<Self> {
        let mut body = Self::default();
        let map = match value {
            Value::Object(map) => map,
            Value::String(text) => {
                body.mode = Some(BodyMode::Raw);
                body.raw = Some(text.clone());
                return Some(body);
            }
            _ => return None,
        };
        for (key, value) in map {
            if !body.read_field(key, value) {
                body.extra.insert(key.clone(), value.clone());
            }
        }
        Some(body)
    }

    /// `false` khi khóa lạ hoặc giá trị có dạng không hiểu được.
    fn read_field(&mut self, key: &str, value: &Value) -> bool {
        match key {
            "mode" => self.mode = scalar(value).map(|name| BodyMode::from_name(&name)),
            "raw" => self.raw = optional_text(value),
            "disabled" => self.disabled = truthy(value),
            "urlencoded" => match Param::list(value, parse_pairs) {
                Some(list) => self.urlencoded = list,
                None => return false,
            },
            "formdata" => match FormPart::list(value) {
                Some(list) => self.formdata = list,
                None => return false,
            },
            "options" => match value {
                Value::Object(options) => self.read_options(options.clone()),
                _ => return value.is_null(),
            },
            "file" => return self.read_file(value),
            "graphql" => return self.read_graphql(value),
            _ => return false,
        }
        true
    }

    fn read_options(&mut self, mut options: Map<String, Value>) {
        if let Some(Value::Object(raw)) = options.get_mut("raw")
            && let Some(language) = raw.get("language").and_then(scalar)
        {
            self.language = Some(language);
            raw.shift_remove("language");
            if raw.is_empty() {
                options.shift_remove("raw");
            }
        }
        keep_rest(&mut self.extra, "options", options);
    }

    fn read_file(&mut self, value: &Value) -> bool {
        let mut map = match value {
            Value::Object(map) => map.clone(),
            Value::String(path) => {
                self.file = Some(FileSource::Path(path.clone()));
                return true;
            }
            _ => return value.is_null(),
        };
        let first_path = |src: &Value| match src {
            Value::Array(list) => list.first().and_then(scalar),
            other => scalar(other),
        };
        if let Some(path) = map.get("src").and_then(first_path) {
            self.file = Some(FileSource::Path(path));
            map.shift_remove("src");
        } else if let Some(content) = map.get("content").and_then(scalar) {
            self.file = Some(FileSource::Content(content));
            map.shift_remove("content");
        }
        keep_rest(&mut self.extra, "file", map);
        true
    }

    fn read_graphql(&mut self, value: &Value) -> bool {
        let map = match value {
            Value::Object(map) => map,
            Value::String(query) => {
                self.graphql = Some(GraphQl {
                    query: query.clone(),
                    ..GraphQl::default()
                });
                return true;
            }
            _ => return value.is_null(),
        };
        let mut graphql = GraphQl::default();
        let mut rest = Map::new();
        for (key, value) in map {
            match key.as_str() {
                "query" => graphql.query = value_to_text(value),
                "variables" => graphql.variables = Some(value.clone()).filter(|v| !v.is_null()),
                "operationName" => graphql.operation_name = optional_text(value),
                _ => {
                    rest.insert(key.clone(), value.clone());
                }
            }
        }
        self.graphql = Some(graphql);
        keep_rest(&mut self.extra, "graphql", rest);
        true
    }

    pub(crate) fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "mode", self.mode.as_ref().map(BodyMode::name));
        put(&mut map, "raw", self.raw.as_deref());
        put_list(
            &mut map,
            "urlencoded",
            self.urlencoded.iter().map(Param::to_value).collect(),
        );
        put_list(
            &mut map,
            "formdata",
            self.formdata.iter().map(FormPart::to_value).collect(),
        );
        let file = self.file.as_ref().map(|file| match file {
            FileSource::Path(path) => json!({ "src": path }),
            FileSource::Content(content) => json!({ "content": content }),
        });
        put(&mut map, "file", file);
        let graphql = self.graphql.as_ref().map(|graphql| {
            let mut map = Map::new();
            put(&mut map, "query", Some(graphql.query.as_str()));
            put(&mut map, "operationName", graphql.operation_name.as_deref());
            put(&mut map, "variables", graphql.variables.clone());
            Value::Object(map)
        });
        put(&mut map, "graphql", graphql);
        let language = self.language.as_ref();
        put(
            &mut map,
            "options",
            language.map(|name| json!({ "raw": { "language": name } })),
        );
        put(&mut map, "disabled", self.disabled.then_some(true));
        merge(&mut map, &self.extra);
        Value::Object(map)
    }
}
