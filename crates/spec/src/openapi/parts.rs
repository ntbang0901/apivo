//! Parameters, contents, examples and responses.

use super::{Reader, expect, operation::described};
use crate::{
    files::Issue,
    model::{Content, Encoding, Example, ExampleValue, Param, Place, Response, Style},
    read::{Node, Value},
};

impl<'a> Reader<'_, 'a> {
    pub(super) fn param(&self, node: &'a Node) -> Result<Param<'a>, Issue> {
        let place = match node.string("in") {
            "path" => Place::Path,
            "query" => Place::Query,
            "header" => Place::Header,
            "cookie" => Place::Cookie,
            "querystring" => Place::QueryString,
            "" => {
                return Err(Issue::new(
                    node.at,
                    "the in field that says where it goes is missing",
                ));
            }
            other => {
                let text = format!("cannot place a parameter in {other}");
                return Err(Issue::new(node.at, text));
            }
        };
        self.param_at(node, place)
    }

    pub(super) fn param_at(&self, node: &'a Node, place: Place) -> Result<Param<'a>, Issue> {
        let name = node.string("name");
        if name.is_empty() {
            return Err(Issue::new(node.at, "the name is missing"));
        }
        Ok(self.described(name, node, place))
    }

    /// The shared part of parameters and response headers, whose name lives outside.
    fn described(&self, name: &'a str, node: &'a Node, place: Place) -> Param<'a> {
        let first = match place {
            Place::Path | Place::Header => Style::Simple,
            _ => Style::Form,
        };
        let (style, explodes) = match node.string("collectionFormat") {
            _ if !self.is_swagger => {
                let style = style(node.string("style")).unwrap_or(first);
                let explodes = node.flag("explode").unwrap_or(style == Style::Form);
                (style, explodes || style == Style::DeepObject)
            }
            "ssv" => (Style::Spaces, false),
            "tsv" => (Style::Tabs, false),
            "pipes" => (Style::Pipes, false),
            "multi" => (Style::Form, true),
            _ => (first, false),
        };
        let content = node.get("content").and_then(|all| all.entries().first());
        let content = content.map(|(media, content)| (&**media, content));
        // Swagger 2.0 puts the data type on the parameter itself, so it is also a schema.
        let own = self.is_swagger || node.has("type");
        let schema = match content {
            Some((_, content)) => content.get("schema"),
            None => node.get("schema").or(own.then_some(node)),
        };
        let examples = self.examples(content.map_or(node, |(_, content)| content));
        Param {
            name,
            place,
            is_required: place == Place::Path || node.is_on("required"),
            is_deprecated: node.is_on("deprecated"),
            description: node.string("description"),
            style,
            explodes,
            media: content.map(|(media, _)| media),
            schema,
            examples,
        }
    }

    pub(super) fn contents(&self, node: &'a Node, issues: &mut Vec<Issue>) -> Vec<Content<'a>> {
        let mut contents = vec![];
        for (media, content) in expect::group(node, "content", issues) {
            match self.refs.follow(content) {
                Ok(content) => contents.push(self.content(media, content)),
                Err(issue) => issues.push(Issue::new(
                    issue.at,
                    format!("content {media} was skipped: {}", issue.text),
                )),
            }
        }
        contents
    }

    fn content(&self, media: &'a str, node: &'a Node) -> Content<'a> {
        let encodings = node.get("encoding").map(Node::entries).unwrap_or_default();
        Content {
            media,
            schema: node.get("schema").or_else(|| node.get("itemSchema")),
            examples: self.examples(node),
            fields: vec![],
            encodings: encodings
                .iter()
                .map(|(name, node)| {
                    let encoding = Encoding {
                        media: node.get("contentType").and_then(Node::plain),
                        style: style(node.string("style")),
                        explodes: node.flag("explode"),
                    };
                    (&**name, encoding)
                })
                .collect(),
        }
    }

    /// `example`, then each of `examples`.
    fn examples(&self, node: &'a Node) -> Vec<Example<'a>> {
        let one = node.get("example").or_else(|| node.get("x-example"));
        let mut found: Vec<Example> = one.map(Example::data).into_iter().collect();
        let many = node.get("examples");
        // Some copy the JSON Schema style, an unnamed list of values.
        found.extend(
            many.map(Node::list)
                .unwrap_or_default()
                .iter()
                .map(Example::data),
        );
        for (name, node) in many.map(Node::entries).unwrap_or_default() {
            let Ok(node) = self.refs.follow(node) else {
                continue;
            };
            let value = ["value", "dataValue"].iter().find_map(|key| node.get(key));
            let value = value.map(ExampleValue::Data).or_else(|| {
                let raw = node.get("serializedValue").and_then(Node::text);
                raw.map(ExampleValue::Raw)
            });
            let outside = || {
                let address = node.get("externalValue")?.text()?;
                let found = self.refs.target(node.at.file, address).ok()?;
                Some(ExampleValue::Data(found))
            };
            if let Some(value) = value.or_else(outside) {
                found.push(Example {
                    name,
                    summary: node.string("summary"),
                    value,
                });
            }
        }
        found
    }

    pub(super) fn responses(&self, node: &'a Node, issues: &mut Vec<Issue>) -> Vec<Response<'a>> {
        let mut responses = vec![];
        for (status, response) in expect::group(node, "responses", issues) {
            if status.starts_with("x-") {
                continue;
            }
            match self.refs.follow(response) {
                Ok(found) if found.is_map() || matches!(found.value, Value::Null) => {
                    let mut one = self.response(status, found, node, issues);
                    one.description = described(response, one.description);
                    responses.push(one);
                }
                Ok(found) => issues.push(Issue::new(
                    found.at,
                    format!("response {status} was skipped because its content is not a mapping"),
                )),
                Err(issue) => issues.push(Issue::new(
                    issue.at,
                    format!("response {status} was skipped: {}", issue.text),
                )),
            }
        }
        responses
    }

    fn response(
        &self,
        status: &'a str,
        node: &'a Node,
        operation: &'a Node,
        issues: &mut Vec<Issue>,
    ) -> Response<'a> {
        let headers = node.get("headers").map(Node::entries).unwrap_or_default();
        let headers = headers.iter().filter_map(|(name, header)| {
            let header = self.refs.follow(header).ok()?;
            Some(self.described(name, header, Place::Header))
        });
        Response {
            status,
            description: node.string("description"),
            headers: headers.collect(),
            contents: if self.is_swagger {
                self.swagger_contents(node, operation)
            } else {
                self.contents(node, issues)
            },
        }
    }

    fn swagger_contents(&self, node: &'a Node, operation: &'a Node) -> Vec<Content<'a>> {
        let examples = node.get("examples").map(Node::entries).unwrap_or_default();
        let schema = node.get("schema");
        if schema.is_none() && examples.is_empty() {
            return vec![];
        }
        let own = operation.strings("produces");
        let mut kinds = if own.is_empty() {
            self.produces.clone()
        } else {
            own
        };
        for (media, _) in examples {
            if media.contains('/') && !kinds.contains(&&**media) {
                kinds.push(media);
            }
        }
        if kinds.is_empty() {
            kinds.push("application/json");
        }
        let content = |media: &'a str| Content {
            media,
            schema,
            examples: examples
                .iter()
                .filter(|(name, _)| **name == *media)
                .map(|(_, node)| Example::data(node))
                .collect(),
            ..Content::default()
        };
        kinds.into_iter().map(content).collect()
    }
}

fn style(name: &str) -> Option<Style> {
    Some(match name {
        "simple" => Style::Simple,
        "label" => Style::Label,
        "matrix" => Style::Matrix,
        "form" | "cookie" => Style::Form,
        "spaceDelimited" => Style::Spaces,
        "pipeDelimited" => Style::Pipes,
        "deepObject" => Style::DeepObject,
        _ => return None,
    })
}
