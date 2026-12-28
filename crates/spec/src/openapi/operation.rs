use super::{Reader, docs, expect, security, servers};
use crate::{
    files::Issue,
    model::{Body, Content, Operation, Param, Place},
    read::Node,
};

const METHODS: [&str; 9] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace", "query",
];

impl<'a> Reader<'_, 'a> {
    /// Every operation at one path. Only the broken part is dropped.
    pub(super) fn path_item(
        &self,
        path: &'a str,
        node: &'a Node,
        operations: &mut Vec<Operation<'a>>,
        issues: &mut Vec<Issue>,
    ) {
        let item = match self.refs.follow(node) {
            Ok(item) => item,
            Err(issue) => {
                let text = format!("requests at {path} were skipped: {}", issue.text);
                issues.push(Issue::new(issue.at, text));
                node
            }
        };
        if !item.is_map() {
            let text = format!("{path} has no requests because its content is not a mapping");
            issues.push(Issue::new(node.at, text));
            return;
        }
        // Parameters or requests of this path may still be declared next to `$ref`.
        let mut owners = vec![item];
        if !std::ptr::eq(item, node) {
            owners.push(node);
        }
        let entries = owners.iter().flat_map(|owner| {
            let known = owner.entries().iter();
            let known =
                known.filter(|(name, _)| METHODS.contains(&name.to_ascii_lowercase().as_str()));
            let more = owner.get("additionalOperations").map(Node::entries);
            known.chain(more.unwrap_or_default())
        });
        for (name, operation) in entries {
            let method = name.to_ascii_uppercase();
            match self.refs.follow(operation) {
                Ok(found) if found.is_map() => {
                    operations.push(self.operation(method, path, found, &owners));
                }
                Ok(found) => issues.push(Issue::new(
                    found.at,
                    format!("{method} {path} was skipped because its content is not a mapping"),
                )),
                Err(issue) => issues.push(Issue::new(
                    issue.at,
                    format!("{method} {path} was skipped: {}", issue.text),
                )),
            }
        }
    }

    fn operation(
        &self,
        method: String,
        path: &'a str,
        node: &'a Node,
        owners: &[&'a Node],
    ) -> Operation<'a> {
        let general = |key| {
            let mut texts = owners.iter().rev().map(|owner| owner.string(key));
            texts.find(|text| !text.is_empty()).unwrap_or_default()
        };
        let either = |key| match node.string(key) {
            "" => general(key),
            text => text,
        };
        let mut issues = vec![];
        let (params, inside) = self.params(node, owners, &mut issues);
        let own_servers = std::iter::once(&node).chain(owners.iter().rev());
        let own_servers = own_servers.map(|owner| servers(owner));
        let own_servers = own_servers.into_iter().find(|servers| !servers.is_empty());
        let mut operation = Operation {
            method,
            path,
            id: node.string("operationId").trim(),
            summary: either("summary").trim(),
            description: either("description"),
            docs: docs(node),
            tags: node.strings("tags"),
            is_deprecated: node.is_on("deprecated"),
            params,
            body: if self.is_swagger {
                self.swagger_body(node, inside)
            } else {
                self.body(node, &mut issues)
            },
            responses: self.responses(node, &mut issues),
            security: node.get("security").map(security::needs),
            servers: own_servers.unwrap_or_default(),
            callbacks: vec![],
            issues,
            at: node.at,
        };
        for (name, callback) in expect::group(node, "callbacks", &mut operation.issues) {
            match self.refs.follow(callback) {
                Ok(callback) => {
                    let before = operation.callbacks.len();
                    for (address, item) in callback.entries() {
                        let (callbacks, issues) = (&mut operation.callbacks, &mut operation.issues);
                        self.path_item(address, item, callbacks, issues);
                    }
                    for one in &mut operation.callbacks[before..] {
                        if one.summary.is_empty() {
                            one.summary = name;
                        }
                    }
                }
                Err(issue) => operation.issues.push(Issue::new(
                    issue.at,
                    format!("callback {name} was skipped: {}", issue.text),
                )),
            }
        }
        operation
    }

    /// Operation parameters replace path-level ones of the same name. The second part holds what Swagger 2.0 declares as
    /// parameters but really goes in the body.
    fn params(
        &self,
        node: &'a Node,
        owners: &[&'a Node],
        issues: &mut Vec<Issue>,
    ) -> (Vec<Param<'a>>, Vec<&'a Node>) {
        let mut params: Vec<Param> = vec![];
        let mut inside: Vec<&Node> = vec![];
        for owner in owners.iter().chain([&node]) {
            let list = expect::list(owner, "parameters", issues);
            for (index, param) in list.iter().enumerate() {
                let found = self.refs.follow(param).and_then(|found| {
                    if matches!(found.string("in"), "body" | "formData") {
                        let same = |known: &&Node| {
                            known.string("name") != found.string("name")
                                || known.string("in") != found.string("in")
                        };
                        inside.retain(same);
                        inside.push(found);
                        return Ok(None);
                    }
                    let mut found = self.param(found)?;
                    found.description = described(param, found.description);
                    Ok(Some(found))
                });
                match found {
                    Ok(Some(param)) => {
                        params
                            .retain(|known| known.name != param.name || known.place != param.place);
                        params.push(param);
                    }
                    Ok(None) => {}
                    Err(issue) => issues.push(Issue::new(
                        issue.at,
                        format!("parameter {} was skipped: {}", index + 1, issue.text),
                    )),
                }
            }
        }
        (params, inside)
    }

    fn body(&self, node: &'a Node, issues: &mut Vec<Issue>) -> Option<Body<'a>> {
        let node = node.get("requestBody")?;
        match self.refs.follow(node) {
            Ok(body) if !body.is_map() => {
                let text = "the body was left empty because its content is not a mapping";
                issues.push(Issue::new(body.at, text));
                None
            }
            Ok(body) => Some(Body {
                description: described(node, body.string("description")),
                contents: self.contents(body, issues),
            }),
            Err(issue) => {
                let text = format!("the body was left empty: {}", issue.text);
                issues.push(Issue::new(issue.at, text));
                None
            }
        }
    }

    fn swagger_body(&self, node: &'a Node, inside: Vec<&'a Node>) -> Option<Body<'a>> {
        let own = node.strings("consumes");
        let consumes = if own.is_empty() {
            self.consumes.clone()
        } else {
            own
        };
        if let Some(body) = inside.iter().find(|param| param.string("in") == "body") {
            let kinds = if consumes.is_empty() {
                vec!["application/json"]
            } else {
                consumes
            };
            let content = |media| Content {
                media,
                schema: body.get("schema"),
                examples: swagger_examples(body, media),
                ..Content::default()
            };
            return Some(Body {
                description: body.string("description"),
                contents: kinds.into_iter().map(content).collect(),
            });
        }
        if inside.is_empty() {
            return None;
        }
        let has_file = inside.iter().any(|param| param.string("type") == "file");
        let is_form =
            |media: &&str| media.starts_with("multipart/") || media.contains("urlencoded");
        let mut kinds: Vec<&str> = consumes.into_iter().filter(is_form).collect();
        if has_file {
            kinds.retain(|media| media.starts_with("multipart/"));
        }
        if kinds.is_empty() {
            kinds.push(if has_file {
                "multipart/form-data"
            } else {
                "application/x-www-form-urlencoded"
            });
        }
        let fields: Vec<Param> = inside
            .iter()
            .filter_map(|param| self.param_at(param, Place::Query).ok())
            .collect();
        let content = |media| Content {
            media,
            fields: fields.clone(),
            ..Content::default()
        };
        Some(Body {
            description: "",
            contents: kinds.into_iter().map(content).collect(),
        })
    }
}

/// A description written next to `$ref` says more than the one at the target.
pub(super) fn described<'a>(node: &'a Node, found: &'a str) -> &'a str {
    match node.string("description") {
        "" => found,
        own => own,
    }
}

/// Swagger 2.0 has no place for body examples, so many tools invent their own key.
fn swagger_examples<'a>(body: &'a Node, media: &str) -> Vec<crate::model::Example<'a>> {
    let examples = body.get("x-examples").or_else(|| body.get("x-example"));
    let mut entries = examples.map(Node::entries).unwrap_or_default().iter();
    let same = entries.find(|(name, _)| **name == *media);
    same.map(|(_, node)| crate::model::Example::data(node))
        .into_iter()
        .collect()
}
