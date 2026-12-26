//! Cây tài nguyên của RAML thành danh sách địa chỉ và operation.

use super::{Converter, merge, named, types};
use crate::read::{At, Node, Value};

const METHODS: [&str; 9] = [
    "get", "post", "put", "patch", "delete", "options", "head", "trace", "connect",
];
const DEEPEST: usize = 60;

type Entries = Vec<(Box<str>, Node)>;

impl Converter<'_> {
    pub(super) fn paths(&mut self, root: &Node) -> Node {
        let mut paths: Entries = vec![];
        self.resources(root, "", &[], &mut paths, 0);
        Node::new(root.at, Value::Map(paths))
    }

    /// `inherited` là các tham số nằm trong phần địa chỉ của tài nguyên cha.
    fn resources(
        &mut self,
        node: &Node,
        above: &str,
        inherited: &[(String, Node)],
        paths: &mut Entries,
        depth: usize,
    ) {
        if depth > DEEPEST {
            return;
        }
        for (part, resource) in node.entries() {
            if !part.starts_with('/') {
                continue;
            }
            let path = format!("{above}{part}");
            let whole = self.with_resource_type(resource.clone(), &path, 0);
            let mut uri = inherited.to_vec();
            for key in ["baseUriParameters", "uriParameters"] {
                uri.extend(named(whole.get(key)));
            }
            let mut item: Entries = vec![];
            let general = [
                ("description", "description"),
                ("displayName", "x-displayName"),
            ];
            for (key, new) in general {
                item.extend(whole.get(key).map(|node| (new.into(), node.clone())));
            }
            for (name, method) in whole.entries() {
                let method_name = name.to_ascii_lowercase();
                if !METHODS.contains(&method_name.as_str()) {
                    continue;
                }
                let method = self.with_traits(method.clone(), &whole, &path, &method_name);
                let operation = self.operation(&method, &whole, &path, &uri);
                item.push((method_name.into(), operation));
            }
            if whole
                .entries()
                .iter()
                .any(|(name, _)| METHODS.contains(&&**name))
            {
                paths.push((
                    path.as_str().into(),
                    Node::new(resource.at, Value::Map(item)),
                ));
            }
            self.resources(&whole, &path, &uri, paths, depth + 1);
        }
    }

    /// Đắp tài nguyên lên `type` của nó, và lên `type` của `type` đó.
    fn with_resource_type(&mut self, resource: Node, path: &str, depth: usize) -> Node {
        let Some((name, values)) = resource.get("type").and_then(applied) else {
            return resource;
        };
        if depth > 10 {
            return resource;
        }
        let at = resource.at;
        let from = resource.get("type").map_or(at, |node| node.at);
        let Some(full) = self.full_name(&self.resource_types, &name, from.file) else {
            self.issue(from, format!("không có resourceType nào tên là {name}"));
            return resource;
        };
        let known = self.resource_types.iter().find(|(known, _)| *known == full);
        let Some((_, declared)) = known.cloned() else {
            return resource;
        };
        let mut values = values;
        values.extend(reserved(path, at));
        let base = without_unused(declared, &resource);
        let base = self.filled(&base, &values, from);
        let base = self.with_resource_type(base, path, depth + 1);
        merge::over(resource.without("type"), base.without("usage"))
    }

    /// Đắp phương thức lên các trait của nó và của tài nguyên chứa nó.
    fn with_traits(&mut self, method: Node, resource: &Node, path: &str, name: &str) -> Node {
        let mut whole = method;
        let own = whole.get("is").cloned();
        for list in [own.as_ref(), resource.get("is")].into_iter().flatten() {
            for one in list.list() {
                let Some((trait_name, mut values)) = applied(one) else {
                    continue;
                };
                let Some(full) = self.full_name(&self.traits, &trait_name, one.at.file) else {
                    self.issue(one.at, format!("không có trait nào tên là {trait_name}"));
                    continue;
                };
                values.extend(reserved(path, one.at));
                values.push(("methodName".into(), Node::text_at(one.at, name)));
                let known = self.traits.iter().find(|(known, _)| *known == full);
                if let Some((_, declared)) = known.cloned() {
                    let base = self.filled(&declared, &values, one.at);
                    let (own, base) = self.same_body(whole, base);
                    whole = merge::over(own, without_unused(base, &Node::EMPTY).without("usage"));
                }
            }
        }
        whole
    }

    fn filled(&mut self, declared: &Node, values: &[(String, Node)], at: At) -> Node {
        let mut missing = vec![];
        let node = merge::fill(declared, values, &mut missing);
        // `methodName` chỉ biết được khi đắp vào từng phương thức.
        for name in missing.iter().filter(|name| *name != "methodName") {
            self.issue(at, format!("chưa cho giá trị của <<{name}>>"));
        }
        node
    }

    /// Một bên ghi kiểu nội dung còn bên kia không thì phải viết lại cho giống nhau mới đắp được.
    fn same_body(&self, own: Node, base: Node) -> (Node, Node) {
        let has_media = |node: &Node| node.get("body").is_some_and(has_media);
        if own.has("body") && base.has("body") && has_media(&own) != has_media(&base) {
            return (self.with_media(own), self.with_media(base));
        }
        (own, base)
    }

    fn with_media(&self, mut node: Node) -> Node {
        if let Value::Map(entries) = &mut node.value {
            for (key, body) in entries {
                if **key == *"body" && !has_media(body) {
                    let at = body.at;
                    let inside = std::mem::take(body);
                    let media = self.media.iter();
                    let entries = media.map(|media| (media.as_str(), inside.clone()));
                    *body = Node::map_at(at, entries.collect());
                }
            }
        }
        node
    }

    fn operation(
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
            // RAML tự hiểu tên này, không cần khai.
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
                // RAML 0.8 cho ghi nhiều cách khai cho cùng một tham số.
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
        // Form của RAML 0.8 khai từng ô như khai tham số.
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

fn has_media(body: &Node) -> bool {
    body.entries().iter().any(|(key, _)| key.contains('/'))
}

/// `tên` hoặc `{tên: {tham số: giá trị}}`.
fn applied(node: &Node) -> Option<(String, Vec<(String, Node)>)> {
    if let Some(name) = node.plain() {
        return Some((name.to_owned(), vec![]));
    }
    let (name, values) = node.entries().first()?;
    Some((name.to_string(), named(Some(values))))
}

/// Tham số mà RAML tự cho mọi resourceType và trait.
fn reserved(path: &str, at: At) -> [(String, Node); 2] {
    let last = path
        .rsplit('/')
        .find(|part| !part.is_empty() && !part.contains('{'));
    [
        ("resourcePath".into(), Node::text_at(at, path)),
        (
            "resourcePathName".into(),
            Node::text_at(at, last.unwrap_or_default()),
        ),
    ]
}

/// `post?` trong resourceType chỉ có nghĩa khi tài nguyên tự khai `post`.
fn without_unused(mut base: Node, own: &Node) -> Node {
    if let Value::Map(entries) = &mut base.value {
        entries.retain_mut(|(key, _)| {
            let Some(name) = key.strip_suffix('?') else {
                return true;
            };
            let name: Box<str> = name.into();
            let is_used = own.has(&name) || !METHODS.contains(&&*name);
            *key = name;
            is_used
        });
    }
    base
}
