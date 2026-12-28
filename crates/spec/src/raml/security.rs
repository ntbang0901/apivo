use super::Converter;
use crate::read::{At, Node, Value};

impl Converter<'_> {
    pub(super) fn all_security(&mut self, at: At) -> Node {
        let mut entries = vec![];
        for (name, node) in self.security.clone() {
            let mut scheme = scheme(&node);
            if let (Value::Map(entries), Some(text)) = (&mut scheme.value, node.get("description"))
            {
                entries.push(("description".into(), text.clone()));
            }
            entries.push((name.into(), scheme));
        }
        Node::new(at, Value::Map(entries))
    }

    /// `securedBy: [a, {b: {scopes: […]}}, null]`, where `null` means nothing is needed.
    pub(super) fn secured_by(&mut self, node: &Node) -> Node {
        let ways = match &node.value {
            Value::List(items) => items.as_slice(),
            _ => std::slice::from_ref(node),
        };
        let mut found = vec![];
        for way in ways {
            let mut entries: Vec<(Box<str>, Node)> = vec![];
            let mut add = |name: &str, settings: Option<&Node>| {
                let full = self.full_name(&self.security, name, way.at.file);
                let scopes = settings
                    .map(|node| node.strings("scopes"))
                    .unwrap_or_default();
                let scopes = scopes.into_iter().map(|scope| Node::text_at(way.at, scope));
                let scopes = Node::new(way.at, Value::List(scopes.collect()));
                entries.push((full.unwrap_or_else(|| name.to_owned()).into(), scopes));
            };
            match way.plain() {
                Some(name) => add(name, None),
                None => {
                    for (name, settings) in way.entries() {
                        add(name, Some(settings));
                    }
                }
            }
            found.push(Node::new(way.at, Value::Map(entries)));
        }
        Node::new(node.at, Value::List(found))
    }
}

fn scheme(node: &Node) -> Node {
    let at = node.at;
    let text = |text: &str| Node::text_at(at, text);
    let settings = node.get("settings").unwrap_or(&Node::EMPTY);
    let http = |name: &str| Node::map_at(at, vec![("type", text("http")), ("scheme", text(name))]);
    match node.string("type") {
        "OAuth 2.0" => {
            let mut flows = vec![];
            let mut grants = settings.strings("authorizationGrants");
            if grants.is_empty() {
                grants.push("authorization_code");
            }
            for grant in grants {
                let name = match grant {
                    "authorization_code" | "code" => "authorizationCode",
                    "implicit" | "token" => "implicit",
                    "password" | "owner" => "password",
                    "client_credentials" | "credentials" => "clientCredentials",
                    _ => continue,
                };
                let scopes = settings.strings("scopes");
                let scopes = scopes.into_iter().map(|scope| (scope, text("")));
                let flow = vec![
                    (
                        "authorizationUrl",
                        text(settings.string("authorizationUri")),
                    ),
                    ("tokenUrl", text(settings.string("accessTokenUri"))),
                    ("scopes", Node::map_at(at, scopes.collect())),
                ];
                flows.push((name, Node::map_at(at, flow)));
            }
            Node::map_at(
                at,
                vec![("type", text("oauth2")), ("flows", Node::map_at(at, flows))],
            )
        }
        "Basic Authentication" => http("basic"),
        "OAuth 1.0" => Node::map_at(at, vec![("type", text("oauth1"))]),
        "Digest Authentication" => http("digest"),
        kind => {
            // A custom type only says which headers or params it adds.
            let described = node.get("describedBy").unwrap_or(&Node::EMPTY);
            let places = [("header", "headers"), ("query", "queryParameters")];
            let first = places.into_iter().find_map(|(place, key)| {
                let (name, _) = described.get(key)?.entries().first()?;
                Some((place, name.trim_end_matches('?')))
            });
            match first {
                Some((place, name)) => Node::map_at(
                    at,
                    vec![
                        ("type", text("apiKey")),
                        ("in", text(place)),
                        ("name", text(name)),
                    ],
                ),
                None => Node::map_at(at, vec![("type", text(kind))]),
            }
        }
    }
}
