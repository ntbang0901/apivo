//! `openapi.json`, built from the very list of routes the router uses.

use schemars::{Schema, generate::SchemaSettings};
use serde_json::{Map, Value, json};

use super::{Door, Endpoint, Target};

pub fn document(endpoints: &[Endpoint]) -> Value {
    let mut generator = SchemaSettings::openapi3().into_generator();
    let mut paths = Map::new();
    for endpoint in endpoints {
        let mut one = json!({
            "summary": endpoint.says,
            "responses": { "200": { "description": "Success" } },
        });
        let mut parameters = path_parameters(endpoint.path);
        if let Some(shape) = &endpoint.shape {
            let gives = (shape.gives)(&mut generator);
            one["responses"]["200"]["content"] = content(&gives);
            if ["GET", "DELETE"].contains(&endpoint.method.as_str()) {
                parameters.extend(query_parameters(&(shape.takes_inline)(&mut generator)));
            } else {
                let takes = (shape.takes)(&mut generator);
                one["requestBody"] = json!({ "content": content(&takes) });
            }
        }
        if let Some(query) = endpoint.query {
            parameters.extend(query_parameters(&query(&mut generator)));
        }
        parameters.extend(asked_place(endpoint));
        if !parameters.is_empty() {
            one["parameters"] = parameters.into();
        }
        if !matches!(endpoint.door, Door::Open(_)) {
            one["security"] = json!([{ "token": [] }]);
        }
        let path = paths.entry(endpoint.path).or_insert_with(|| json!({}));
        path[endpoint.method.as_str().to_lowercase()] = one;
    }
    let schemas = generator.take_definitions(true);
    json!({
        "openapi": "3.0.3",
        "info": { "title": "s1post-server", "version": "1" },
        "paths": paths,
        "components": {
            "schemas": schemas,
            "securitySchemes": { "token": { "type": "http", "scheme": "bearer" } },
        },
    })
}

fn content(schema: &Schema) -> Value {
    json!({ "application/json": { "schema": schema } })
}

fn path_parameters(path: &str) -> Vec<Value> {
    path.split('/')
        .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'))
        .map(|name| {
            json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } })
        })
        .collect()
}

/// Where rights are asked when the route reads it from the query, see [`Target`].
fn asked_place(endpoint: &Endpoint) -> Option<Value> {
    let (name, required) = match endpoint.door {
        Door::Key(_, Target::Team) => ("team", false),
        Door::Key(_, Target::Item) if !endpoint.path.contains("{id}") => ("item", true),
        _ => return None,
    };
    let schema = json!({ "type": "string" });
    Some(json!({ "name": name, "in": "query", "required": required, "schema": schema }))
}

fn query_parameters(takes: &Schema) -> Vec<Value> {
    let Some(properties) = takes.get("properties").and_then(Value::as_object) else {
        return vec![];
    };
    let required = takes.get("required").and_then(Value::as_array);
    properties
        .iter()
        .map(|(name, schema)| {
            let required = required.is_some_and(|list| list.iter().any(|one| one == name));
            json!({ "name": name, "in": "query", "required": required, "schema": schema })
        })
        .collect()
}
