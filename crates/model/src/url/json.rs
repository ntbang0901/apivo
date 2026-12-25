use s1post_core::value_to_text;
use serde_json::{Map, Value};

use super::{UrlDef, escape_outside, parse::split_path};
use crate::{
    Param,
    json::{keep_rest, optional_text, put, scalar, variables, write_variables_and_extra},
    param::parse_query,
    substitute::{split_once_outside, split_outside},
};

const KEYS: [&str; 9] = [
    "raw", "protocol", "auth", "host", "port", "path", "query", "hash", "variable",
];

impl UrlDef {
    /// Nhận chuỗi hoặc object của schema v2.1.
    ///
    /// Trong object, các phần đã tách thắng `raw`. `raw` chỉ được dùng khi không có phần nào.
    pub fn from_value(value: &Value) -> Self {
        let map = match value {
            Value::Object(map) => map,
            other => return Self::parse(&scalar(other).unwrap_or_default()),
        };
        let has = |key: &str| map.get(key).is_some_and(|value| !value.is_null());
        let split = ["protocol", "auth", "host", "port", "path"]
            .into_iter()
            .any(has);
        let mut url = match map.get("raw").and_then(scalar) {
            Some(raw) if !split => Self::parse(&raw),
            _ => Self::default(),
        };
        for (key, value) in map {
            if !url.read_field(key, value) {
                url.extra.insert(key.clone(), value.clone());
            }
        }
        url
    }

    /// `false` khi khóa lạ hoặc giá trị có dạng không hiểu được.
    fn read_field(&mut self, key: &str, value: &Value) -> bool {
        // Giá trị null không được xóa phần đã tách từ `raw`.
        if value.is_null() {
            return KEYS.contains(&key);
        }
        match key {
            "raw" => {}
            "protocol" => self.protocol = optional_text(value),
            "port" => self.port = optional_text(value),
            "hash" => self.hash = optional_text(value),
            "auth" => return self.read_auth(value),
            "host" => {
                self.host = match value {
                    Value::Array(labels) if labels.is_empty() => None,
                    Value::Array(labels) => Some(join_texts(labels, ".")),
                    other => Some(value_to_text(other)).filter(|host| !host.is_empty()),
                }
            }
            "path" => {
                self.path = match value {
                    Value::Array(segments) => Some(segments.iter().map(segment_text).collect()),
                    other => {
                        let path = value_to_text(other);
                        let path = path.strip_prefix('/').map_or(path.as_str(), |rest| rest);
                        (value != "").then(|| split_path(path))
                    }
                }
            }
            "query" => match Param::list(value, parse_query) {
                Some(query) => self.query = query,
                None => return false,
            },
            "variable" => match variables(value) {
                Some((list, rests)) => {
                    self.variables = list;
                    if !rests.is_empty() {
                        self.extra.insert(key.to_owned(), rests.into());
                    }
                }
                None => return false,
            },
            _ => return false,
        }
        true
    }

    fn read_auth(&mut self, value: &Value) -> bool {
        let map = match value {
            Value::Object(map) => map,
            other => {
                self.auth = scalar(other);
                return self.auth.is_some();
            }
        };
        let user = map.get("user").and_then(scalar);
        let password = map.get("password").and_then(scalar);
        self.auth = match (user, password) {
            (None, None) => None,
            (user, None) => user.map(|user| escape_outside(&user, &[':'])),
            (user, Some(password)) => {
                let user = escape_outside(&user.unwrap_or_default(), &[':']);
                Some(format!("{user}:{password}"))
            }
        };
        let mut rest = map.clone();
        rest.shift_remove("user");
        rest.shift_remove("password");
        keep_rest(&mut self.extra, "auth", rest);
        true
    }

    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "raw", Some(self.text()));
        put(&mut map, "protocol", self.protocol.as_deref());
        let auth = self.auth.as_deref().map(|auth| {
            let (user, password) = match split_once_outside(auth, ':') {
                Some((user, password)) => (user, Some(password)),
                None => (auth, None),
            };
            let mut map = Map::new();
            put(&mut map, "user", Some(user));
            put(&mut map, "password", password);
            Value::Object(map)
        });
        put(&mut map, "auth", auth);
        put(
            &mut map,
            "host",
            self.host.as_deref().map(|host| split_outside(host, '.')),
        );
        put(&mut map, "port", self.port.as_deref());
        put(&mut map, "path", self.path.clone());
        if !self.query.is_empty() {
            let query: Vec<_> = self.query.iter().map(Param::to_value).collect();
            map.insert("query".into(), query.into());
        }
        put(&mut map, "hash", self.hash.as_deref());
        write_variables_and_extra(&mut map, &self.variables, &self.extra);
        Value::Object(map)
    }
}

fn join_texts(values: &[Value], separator: &str) -> String {
    let texts: Vec<_> = values.iter().map(value_to_text).collect();
    texts.join(separator)
}

/// Schema cho phép một đoạn path là `{"type": "string", "value": "…"}`.
fn segment_text(segment: &Value) -> String {
    value_to_text(segment.get("value").unwrap_or(segment))
}
