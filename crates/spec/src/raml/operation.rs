//! A RAML method into an operation: parameters, body and responses.

use super::{Converter, named, types};
use crate::read::{Node, Value};

type Entries = Vec<(Box<str>, Node)>;

impl Converter<'_> {
    pub(super) fn operation(
        &mut self,
        method: &Node,
        resource: &Node,
        path: &str,
        uri: &[(String, Node)],
    ) -> Node {
        let at = method.at;
        let mut entries: Entries = vec![];
        for (key, new) in [("displayName", "summary"), ("description", "description")] {
            entries.extend(method.get(key).map(|node| (new.into(), node.clone())));
        }
        if method.has("(deprecated)") || method.is_on("deprecated") {
            entries.push(("deprecated".into(), Node::new(at, Value::Bool(true))));
        }
        entries.push(("parameters".into(), self.parameters(method, path, uri)));
        if let Some(body) = method.get("body") {
            let content = vec![("content", self.content(body))];
            entries.push(("requestBody".into(), Node::map_at(body.at, content)));
        }
        let mut responses: Entries = vec![];
        for (status, response) in named(method.get("responses")) {
            let mut one: Entries = vec![];
            one.extend(
                response
                    .get("description")
                    .map(|node| ("description".into(), node.clone())),
            );
            let headers = named(response.get("headers"));
            let headers = headers.into_iter().map(|(name, node)| {
                let (shown, _) = types::presence(&name, &node, true);
                (shown.into(), self.param_schema(&node))
            });
            let headers = Node::new(response.at, Value::Map(headers.collect()));
            one.push(("headers".into(), headers));
            if let Some(body) = response.get("body") {
                one.push(("content".into(), self.content(body)));
            }
            responses.push((status.into(), Node::new(response.at, Value::Map(one))));
        }
        entries.push(("responses".into(), Node::new(at, Value::Map(responses))));
        if let Some(ways) = method
            .get("securedBy")
            .or_else(|| resource.get("securedBy"))
        {
            entries.push(("security".into(), self.secured_by(ways)));
        }
        Node::new(at, Value::Map(entries))
    }

    fn parameters(&mut self, method: &Node, path: &str, uri: &[(String, Node)]) -> Node {
        let mut found = vec![];
        let mut names: Vec<&str> = vec![];
        for piece in path.split('{').skip(1) {
            let name = piece.split('}').next().unwrap_or_default();
            if names.contains(&name) {
                continue;
            }
            names.push(name);
            let declared = uri
                .iter()
                .rev()
                .find(|(known, _)| known.trim_end_matches('?') == name);
            let mut node =
                declared.map_or(Node::map_at(method.at, vec![]), |(_, node)| node.clone());
            // RAML knows this name itself, no declaration needed.
            if name == "mediaTypeExtension" && declared.is_none() {
                node = Node::map_at(
                    method.at,
                    vec![("default", Node::text_at(method.at, ".json"))],
                );
            }
            found.push(self.parameter(name, "path", &node, true));
        }
        for (place, key) in [("query", "queryParameters"), ("header", "headers")] {
            for (name, node) in named(method.get(key)) {
                // RAML 0.8 allows several declarations for the same parameter.
                let node = node.list().first().cloned().unwrap_or(node);
                let (name, is_required) = types::presence(&name, &node, !self.is_old);
                found.push(self.parameter(name, place, &node, is_required));
            }
        }
        if let Some(node) = method.get("queryString") {
            found.push(self.parameter("queryString", "querystring", node, true));
        }
        Node::new(method.at, Value::List(found))
    }

    fn parameter(&mut self, name: &str, place: &str, node: &Node, is_required: bool) -> Node {
        let at = node.at;
        let mut entries = vec![
            ("name", Node::text_at(at, name)),
            ("in", Node::text_at(at, place)),
            ("required", Node::new(at, Value::Bool(is_required))),
        ];
        entries.extend(
            node.get("description")
                .map(|node| ("description", node.clone())),
        );
        entries.push(("schema", self.schema(node, "string", 0)));
        Node::map_at(at, entries)
    }

    fn param_schema(&mut self, node: &Node) -> Node {
        let mut entries = vec![("schema", self.schema(node, "string", 0))];
        entries.extend(
            node.get("description")
                .map(|node| ("description", node.clone())),
        );
        Node::map_at(node.at, entries)
    }

    fn content(&mut self, body: &Node) -> Node {
        let mut contents = vec![];
        if has_media(body) {
            contents.extend(named(Some(body)));
        } else {
            for media in &self.media {
                contents.push((media.clone(), body.clone()));
            }
        }
        let mut entries: Entries = vec![];
        for (media, node) in contents {
            if !media.contains('/') {
                continue;
            }
            entries.push((media.as_str().into(), self.media_type(&node)));
        }
        Node::new(body.at, Value::Map(entries))
    }

    fn media_type(&mut self, node: &Node) -> Node {
        let at = node.at;
        // RAML 0.8 form fields are declared like parameters.
        let schema = match node.get("formParameters") {
            Some(fields) => {
                let mut required = vec![];
                let mut properties: Entries = vec![];
                for (name, field) in named(Some(fields)) {
                    let field = field.list().first().cloned().unwrap_or(field);
                    let (name, is_required) = types::presence(&name, &field, !self.is_old);
                    if is_required {
                        required.push(Node::text_at(at, name));
                    }
                    properties.push((name.into(), self.schema(&field, "string", 0)));
                }
                Node::map_at(
                    at,
                    vec![
                        ("type", Node::text_at(at, "object")),
                        ("properties", Node::new(at, Value::Map(properties))),
                        ("required", Node::new(at, Value::List(required))),
                    ],
                )
            }
            None => self.schema(node, "", 0),
        };
        let mut entries = vec![("schema", schema)];
        let mut named: Entries = vec![];
        for (name, value) in types::examples(node) {
            if name.is_empty() {
                entries.push(("example", value));
            } else {
                named.push((
                    name.as_str().into(),
                    Node::map_at(value.at, vec![("value", value)]),
                ));
            }
        }
        if !named.is_empty() {
            entries.push(("examples", Node::new(at, Value::Map(named))));
        }
        Node::map_at(at, entries)
    }
}

pub(super) fn has_media(body: &Node) -> bool {
    body.entries().iter().any(|(key, _)| key.contains('/'))
}
