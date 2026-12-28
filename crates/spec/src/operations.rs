//! The operations of a spec in self-contained form, to generate mocks: every `$ref` is inlined and every
//! response comes with a sample value.

use s1post_exchange::{Beside, Unreadable};
use serde_json::{Map, Value as Json, json};

use crate::{
    files::Files,
    model::{self, Content, ExampleValue, Scheme, essence, is_json},
    openapi, raml,
    read::Node,
    refs::{Refs, reference},
    schema::{Sampler, Schemas, Side},
};

/// A schema that expands beyond this many parts accepts any value for the rest.
const MOST_PARTS: usize = 5_000;
const DEEPEST: usize = 24;

#[derive(Clone, Debug, Default)]
pub struct Described {
    pub title: String,
    pub operations: Vec<ApiOperation>,
}

#[derive(Clone, Debug, Default)]
pub struct ApiOperation {
    pub method: String,
    /// A changing segment is written `:name`.
    pub path: String,
    pub name: String,
    pub needs_auth: bool,
    /// Header or query name the source uses to send the key.
    pub keys: Vec<String>,
    /// JSON Schema of the request body, when it is JSON.
    pub body: Option<Json>,
    pub replies: Vec<ApiReply>,
}

#[derive(Clone, Debug, Default)]
pub struct ApiReply {
    pub status: u16,
    /// Media type, empty when there is no body.
    pub media: String,
    pub schema: Option<Json>,
    pub sample: Json,
    /// `sample` is the example the spec author provided.
    pub is_example: bool,
}

/// Read OpenAPI, Swagger or RAML.
pub fn operations(bytes: &[u8], beside: &dyn Beside) -> Result<Described, Unreadable> {
    let files = if bytes.starts_with(b"#%RAML") {
        let mut files = Files::alone(bytes, beside)?;
        raml::convert(&mut files, beside)?;
        files
    } else {
        let files = Files::load(bytes, beside)?;
        let root = files.root();
        if !root.has("openapi") && !root.has("swagger") {
            return Err(Unreadable::new(
                "mocks can be generated from OpenAPI, Swagger or RAML documents",
            ));
        }
        files
    };
    let schemas = Schemas::new(Refs::new(&files));
    let api = openapi::read(&schemas.refs);
    let mut sampler = Sampler::new(&schemas, Side::Response, false);
    let operations = api.operations.iter().map(|one| {
        let security = one.security.as_ref().or(api.security.as_ref());
        // An empty alternative means auth is optional.
        let needs_auth =
            security.is_some_and(|ways| !ways.is_empty() && ways.iter().all(|way| !way.is_empty()));
        let body = one
            .body
            .as_ref()
            .and_then(|body| json_content(&body.contents))
            .and_then(|content| content.schema)
            .map(|node| standalone(&schemas.refs, node, Side::Request));
        let needed = security.into_iter().flatten().flatten();
        let keys = needed.filter_map(|need| {
            let scheme = api.schemes.iter().find(|one| one.name == need.scheme)?;
            match scheme.kind {
                Scheme::ApiKey { name, .. } => Some(name.to_owned()),
                _ => None,
            }
        });
        ApiOperation {
            method: one.method.clone(),
            path: colon_path(one.path),
            name: if one.summary.is_empty() {
                one.id.to_owned()
            } else {
                one.summary.to_owned()
            },
            needs_auth,
            keys: keys.collect(),
            body,
            replies: replies(&schemas, &mut sampler, &one.responses),
        }
    });
    Ok(Described {
        title: api.title.to_owned(),
        operations: operations.collect(),
    })
}

fn colon_path(path: &str) -> String {
    let segments = path.split('/').map(|segment| {
        let name = segment
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'));
        match name {
            Some(name) => format!(":{name}"),
            None => segment.to_owned(),
        }
    });
    let path = segments.collect::<Vec<_>>().join("/");
    if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    }
}

fn json_content<'c, 'a>(contents: &'c [Content<'a>]) -> Option<&'c Content<'a>> {
    contents
        .iter()
        .find(|content| is_json(&essence(content.media)))
        .or_else(|| contents.iter().find(|content| content.media.contains('*')))
}

fn replies<'a>(
    schemas: &Schemas<'a>,
    sampler: &mut Sampler<'_, 'a>,
    responses: &[model::Response<'a>],
) -> Vec<ApiReply> {
    let status = |text: &str| match text.to_ascii_uppercase().as_str() {
        "DEFAULT" => None,
        text => text.replace('X', "0").parse::<u16>().ok(),
    };
    let has_success = responses
        .iter()
        .any(|one| status(one.status).is_some_and(|code| (200..300).contains(&code)));
    let mut all = vec![];
    for response in responses {
        let code = match status(response.status) {
            Some(code) => code,
            None if !has_success => 200,
            None => continue,
        };
        let content = json_content(&response.contents).or(response.contents.first());
        let mut reply = ApiReply {
            status: code,
            ..ApiReply::default()
        };
        if let Some(content) = content {
            reply.media = if content.media.contains('*') {
                "application/json".into()
            } else {
                content.media.to_owned()
            };
            reply.schema = content
                .schema
                .map(|node| standalone(&schemas.refs, node, Side::Response));
            let example = content.examples.first().map(|example| match example.value {
                ExampleValue::Data(node) => node.to_json(),
                ExampleValue::Raw(text) => {
                    serde_json::from_str(text).unwrap_or_else(|_| text.into())
                }
            });
            reply.is_example = example.is_some();
            reply.sample = example.unwrap_or_else(|| match content.schema {
                Some(node) if is_json(&essence(&reply.media)) => sampler.sample(node),
                Some(node) if !schemas.is_file(node) => sampler.sample(node),
                _ => Json::Null,
            });
        }
        all.push(reply);
    }
    all.sort_by_key(|one| one.status);
    all
}

struct Walk<'r, 'a> {
    refs: &'r Refs<'a>,
    side: Side,
    /// The `$ref` targets currently open, so a self-referencing schema does not expand forever.
    open: Vec<*const Node>,
    parts: usize,
}

/// A JSON Schema without `$ref`, written in a draft ajv can read.
fn standalone<'a>(refs: &Refs<'a>, node: &'a Node, side: Side) -> Json {
    let mut walk = Walk {
        refs,
        side,
        open: vec![],
        parts: 0,
    };
    walk.schema(node)
}

const SINGLE: [&str; 7] = [
    "items",
    "additionalProperties",
    "not",
    "contains",
    "propertyNames",
    "if",
    "then",
];
const LISTS: [&str; 3] = ["allOf", "anyOf", "oneOf"];
const MAPS: [&str; 2] = ["properties", "patternProperties"];
/// Only for reading, or specific to OpenAPI and misread by ajv.
const DROPPED: [&str; 14] = [
    "$ref",
    "$schema",
    "$id",
    "$defs",
    "definitions",
    "discriminator",
    "xml",
    "example",
    "examples",
    "externalDocs",
    "description",
    "title",
    "deprecated",
    "nullable",
];

impl<'a> Walk<'_, 'a> {
    fn schema(&mut self, node: &'a Node) -> Json {
        self.parts += 1;
        if self.parts > MOST_PARTS || self.open.len() > DEEPEST {
            return json!({});
        }
        if !node.is_map() {
            return node.to_json();
        }
        let followed = reference(node).map(|name| {
            let Ok(target) = self.refs.target(node.at.file, name) else {
                return json!({});
            };
            if self.open.contains(&std::ptr::from_ref(target)) {
                return json!({});
            }
            self.open.push(target);
            let found = self.schema(target);
            self.open.pop();
            found
        });
        let mut out = Map::new();
        for (key, value) in node.entries() {
            let key = &**key;
            if DROPPED.contains(&key) || key.starts_with("x-") {
                continue;
            }
            let value = if SINGLE.contains(&key) || key == "else" {
                match value.list() {
                    [] => self.schema(value),
                    items => items.iter().map(|one| self.schema(one)).collect(),
                }
            } else if LISTS.contains(&key) {
                value.list().iter().map(|one| self.schema(one)).collect()
            } else if MAPS.contains(&key) {
                let children = value.entries().iter();
                let children = children.map(|(name, one)| (name.to_string(), self.schema(one)));
                Json::Object(children.collect())
            } else {
                value.to_json()
            };
            out.insert(key.to_owned(), value);
        }
        self.required(node, &mut out);
        older(node, &mut out);
        match followed {
            Some(found) if out.is_empty() => found,
            Some(found) => json!({ "allOf": [found, out] }),
            None => Json::Object(out),
        }
    }

    /// A field only the server returns is not required from the client, and the reverse.
    fn required(&self, node: &'a Node, out: &mut Map<String, Json>) {
        let hidden = match self.side {
            Side::Request => "readOnly",
            Side::Response => "writeOnly",
        };
        let Some(Json::Array(required)) = out.get_mut("required") else {
            return;
        };
        let properties = node.get("properties");
        required.retain(|name| {
            let property = name
                .as_str()
                .and_then(|name| properties.and_then(|all| all.get(name)));
            let property = property.map(|one| self.refs.follow(one).unwrap_or(one));
            !property.is_some_and(|one| one.is_on(hidden))
        });
    }
}

/// Rewrite OpenAPI 3.0 `nullable` and `exclusiveMinimum: true` as JSON Schema.
fn older(node: &Node, out: &mut Map<String, Json>) {
    if node.is_on("nullable") || node.is_on("x-nullable") {
        if let Some(kind @ Json::String(_)) = out.get_mut("type") {
            *kind = json!([kind.clone(), "null"]);
        }
        if let Some(Json::Array(choices)) = out.get_mut("enum")
            && !choices.contains(&Json::Null)
        {
            choices.push(Json::Null);
        }
    }
    for (flag, limit) in [
        ("exclusiveMinimum", "minimum"),
        ("exclusiveMaximum", "maximum"),
    ] {
        let Some(Json::Bool(is_on)) = out.get(flag).cloned() else {
            continue;
        };
        out.remove(flag);
        if is_on && let Some(value) = out.remove(limit) {
            out.insert(flag.into(), value);
        }
    }
}

#[cfg(test)]
mod tests {
    use s1post_exchange::Alone;
    use serde_json::json;

    use super::operations;
    use crate::{
        files::Files,
        refs::Refs,
        schema::{Schemas, Side},
    };

    const SPEC: &str = r##"{
  "openapi": "3.0.3",
  "info": { "title": "Cửa hàng", "version": "1" },
  "security": [{ "key": [] }],
  "components": {
    "securitySchemes": { "key": { "type": "apiKey", "name": "k", "in": "header" } },
    "schemas": {
      "Node": {
        "type": "object",
        "required": ["id", "name", "children"],
        "properties": {
          "id": { "type": "integer", "readOnly": true, "minimum": 0, "exclusiveMinimum": true },
          "name": { "type": "string", "nullable": true },
          "children": { "type": "array", "items": { "$ref": "#/components/schemas/Node" } }
        }
      }
    }
  },
  "paths": {
    "/nodes/{nodeId}": {
      "put": {
        "security": [],
        "requestBody": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Node" } } } },
        "responses": {
          "200": { "description": "ok", "content": { "application/json": { "schema": {
            "allOf": [{ "$ref": "#/components/schemas/Node" }, { "type": "object", "required": ["kind"], "properties": { "kind": { "enum": ["a", "b"] } } }]
          } } } },
          "404": { "description": "not found", "content": { "application/json": { "schema": {
            "oneOf": [{ "type": "object", "required": ["error"], "properties": { "error": { "type": "string" } } }, { "type": "string" }]
          } } } }
        }
      },
      "get": { "responses": { "default": { "description": "ok" } } }
    }
  }
}"##;

    #[test]
    fn references_are_inlined_and_samples_fit_their_schemas() {
        let found = operations(SPEC.as_bytes(), &Alone).unwrap();
        let put = found
            .operations
            .iter()
            .find(|one| one.method == "PUT")
            .unwrap();
        assert_eq!(put.path, "/nodes/:nodeId");
        assert!(!put.needs_auth);
        assert!(
            found
                .operations
                .iter()
                .any(|one| one.method == "GET" && one.needs_auth)
        );
        let body = put.body.as_ref().unwrap();
        assert_eq!(body["required"], json!(["name", "children"]));
        assert_eq!(body["properties"]["id"]["exclusiveMinimum"], 0);
        assert_eq!(
            body["properties"]["name"]["type"],
            json!(["string", "null"])
        );
        assert_eq!(body["properties"]["children"]["items"], json!({}));
        assert!(!body.to_string().contains("$ref"));
        for reply in &put.replies {
            // The rewritten schema still accepts the sample built from the original one.
            let schema = reply.schema.as_ref().unwrap().to_string();
            let files = Files::alone(schema.as_bytes(), &Alone).unwrap();
            let schemas = Schemas::new(Refs::new(&files));
            assert!(
                schemas.is_valid(&reply.sample, &[files.root()], Side::Response),
                "{} {}",
                reply.sample,
                schema
            );
        }
    }
}
