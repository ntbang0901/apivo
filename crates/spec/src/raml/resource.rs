//! The RAML resource tree into a list of addresses and operations.

use super::{Converter, merge, named, operation::has_media};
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

    /// `inherited` are the parameters in the address part of the parent resource.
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

    /// Apply the resource's `type`, and the `type` of that `type`.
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
            self.issue(from, format!("there is no resourceType named {name}"));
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

    /// Apply to a method its traits and those of the resource that holds it.
    fn with_traits(&mut self, method: Node, resource: &Node, path: &str, name: &str) -> Node {
        let mut whole = method;
        let own = whole.get("is").cloned();
        for list in [own.as_ref(), resource.get("is")].into_iter().flatten() {
            for one in list.list() {
                let Some((trait_name, mut values)) = applied(one) else {
                    continue;
                };
                let Some(full) = self.full_name(&self.traits, &trait_name, one.at.file) else {
                    self.issue(one.at, format!("there is no trait named {trait_name}"));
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
        // `methodName` is only known when applying to each method.
        for name in missing.iter().filter(|name| *name != "methodName") {
            self.issue(at, format!("no value given for <<{name}>>"));
        }
        node
    }

    /// When one side states the media type and the other does not, they have to be rewritten alike to merge.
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
}

/// `name` or `{name: {parameter: value}}`.
fn applied(node: &Node) -> Option<(String, Vec<(String, Node)>)> {
    if let Some(name) = node.plain() {
        return Some((name.to_owned(), vec![]));
    }
    let (name, values) = node.entries().first()?;
    Some((name.to_string(), named(Some(values))))
}

/// Parameters RAML provides to every resourceType and trait.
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

/// `post?` in a resourceType only applies when the resource declares `post` itself.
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
