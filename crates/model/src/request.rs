use s1post_core::Auth;
use serde_json::{Map, Value};

use crate::{
    BodyDef, Extra, Lookup, ModelError, Param, UrlDef, auth,
    json::{merge, put, scalar},
    param::parse_headers,
    substitute,
    substitute::substitute_value,
};

/// A request as the user writes it, with `{{variables}}` intact.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RequestDef {
    /// Exactly as in the file. `resolve` is what uppercases it.
    pub method: String,
    pub url: UrlDef,
    pub headers: Vec<Param>,
    pub body: Option<BodyDef>,
    pub auth: Option<Auth>,
    pub proxy: Option<Value>,
    pub certificate: Option<Value>,
    pub description: Option<Value>,
    pub extra: Extra,
}

impl RequestDef {
    /// Accepts a v2.1 object, a v2.0 object or a URL string.
    pub fn from_value(value: &Value) -> Result<Self, ModelError> {
        let mut request = Self {
            method: "GET".into(),
            ..Self::default()
        };
        let map = match value {
            Value::Object(map) => map,
            Value::String(_) => {
                request.url = UrlDef::from_value(value);
                return Ok(request);
            }
            _ => {
                return Err(ModelError::Shape(
                    "a request must be an object or a URL string".into(),
                ));
            }
        };
        for (key, value) in map {
            if !request.read_field(key, value) {
                request.extra.insert(key.clone(), value.clone());
            }
        }
        Ok(request)
    }

    /// `false` when a key is unknown or a value has a form that is not understood.
    fn read_field(&mut self, key: &str, value: &Value) -> bool {
        let present = || Some(value.clone()).filter(|value| !value.is_null());
        match key {
            "method" => match scalar(value) {
                Some(method) => self.method = method,
                None => return value.is_null(),
            },
            "url" => self.url = UrlDef::from_value(value),
            "header" => match Param::list(value, parse_headers) {
                Some(headers) => self.headers = headers,
                None => return false,
            },
            "body" => {
                self.body = BodyDef::from_value(value);
                // `null` is kept in `extra`: scripts tell it apart from a missing `body`.
                return self.body.is_some();
            }
            "auth" => self.auth = auth::read(value, &mut self.extra),
            "proxy" => self.proxy = present(),
            "certificate" => self.certificate = present(),
            "description" => self.description = present(),
            _ => return false,
        }
        true
    }

    /// The v2.1 form. This is also what scripts see through `pm.request`.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "method", Some(self.method.as_str()));
        // `header` is always present for scripts, unless `extra` holds a value that is not understood.
        if !self.headers.is_empty() || !self.extra.contains_key("header") {
            let headers: Vec<_> = self.headers.iter().map(Param::to_value).collect();
            put(&mut map, "header", Some(headers));
        }
        put(&mut map, "body", self.body.as_ref().map(BodyDef::to_value));
        put(&mut map, "url", Some(self.url.to_value()));
        put(&mut map, "auth", self.auth.as_ref().map(auth::write));
        put(&mut map, "proxy", self.proxy.clone());
        put(&mut map, "certificate", self.certificate.clone());
        put(&mut map, "description", self.description.clone());
        merge(&mut map, &self.extra);
        Value::Object(map)
    }

    /// Substitutes variables in every piece of text except descriptions. Names not found are added to `missing`,
    /// once each; variables that only appear in disabled rows do not count.
    pub fn resolve(&self, lookup: &dyn Lookup, missing: &mut Vec<String>) -> RequestDef {
        let method = substitute(&self.method, lookup, missing)
            .trim()
            .to_uppercase();
        RequestDef {
            method: if method.is_empty() {
                "GET".into()
            } else {
                method
            },
            url: self.url.resolve(lookup, missing),
            headers: self
                .headers
                .iter()
                .map(|h| h.resolve(lookup, missing))
                .collect(),
            body: self.body.as_ref().map(|body| body.resolve(lookup, missing)),
            auth: self.auth.as_ref().map(|auth| Auth {
                kind: auth.kind.clone(),
                params: auth
                    .params
                    .iter()
                    .map(|(key, value)| (key.clone(), substitute_value(value, lookup, missing)))
                    .collect(),
            }),
            proxy: self
                .proxy
                .as_ref()
                .map(|value| substitute_value(value, lookup, missing)),
            certificate: self
                .certificate
                .as_ref()
                .map(|value| substitute_value(value, lookup, missing)),
            description: self.description.clone(),
            extra: self.extra.clone(),
        }
    }
}
