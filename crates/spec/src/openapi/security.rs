use super::{Reader, expect};
use crate::{
    files::Issue,
    model::{Api, Flow, FlowKind, NamedScheme, Need, Place, Scheme, Security},
    read::Node,
};

/// Mục `security`: danh sách các cách, mỗi cách là một nhóm scheme phải có cùng lúc.
pub(super) fn needs(node: &Node) -> Security<'_> {
    let ways = expect::one_or_many(node).iter().map(|way| {
        way.entries()
            .iter()
            .map(|(scheme, scopes)| Need {
                scheme,
                scopes: scopes.list().iter().filter_map(Node::plain).collect(),
            })
            .collect()
    });
    ways.collect()
}

impl<'a> Reader<'_, 'a> {
    pub(super) fn schemes(&self, root: &'a Node, api: &mut Api<'a>) {
        let components = root.get("components").unwrap_or(&Node::EMPTY);
        let all = components
            .get("securitySchemes")
            .or_else(|| root.get("securityDefinitions"));
        for (name, node) in all.map(Node::entries).unwrap_or_default() {
            match self.refs.follow(node) {
                Ok(node) => api.schemes.push(NamedScheme {
                    name,
                    description: node.string("description").trim(),
                    kind: scheme(node),
                }),
                Err(issue) => api.issues.push(Issue::new(
                    issue.at,
                    format!("cách xác thực {name} bị bỏ qua: {}", issue.text),
                )),
            }
        }
    }
}

fn scheme(node: &Node) -> Scheme<'_> {
    match node.string("type") {
        "basic" => Scheme::Basic,
        "apiKey" | "apikey" => Scheme::ApiKey {
            name: node.string("name"),
            place: match node.string("in") {
                "query" => Place::Query,
                "cookie" => Place::Cookie,
                _ => Place::Header,
            },
        },
        "http" => match node.string("scheme") {
            name if name.eq_ignore_ascii_case("basic") => Scheme::Basic,
            name if name.eq_ignore_ascii_case("bearer") => Scheme::Bearer,
            name if name.eq_ignore_ascii_case("digest") => Scheme::Digest,
            name => Scheme::Http(name),
        },
        "oauth2" => Scheme::OAuth(flows(node)),
        "openIdConnect" => Scheme::OpenId {
            url: node.string("openIdConnectUrl"),
        },
        // Chỉ RAML có kiểu này.
        "oauth1" => Scheme::OAuth1,
        "mutualTLS" => Scheme::ClientCertificate,
        other => Scheme::Unknown(other),
    }
}

fn flows(node: &Node) -> Vec<Flow<'_>> {
    let mut flows: Vec<Flow> = match node.get("flows") {
        Some(all) => all
            .entries()
            .iter()
            .filter_map(|(name, flow)| read_flow(name, flow))
            .collect(),
        // Swagger 2.0 chỉ có một luồng cho mỗi scheme.
        None => read_flow(node.string("flow"), node).into_iter().collect(),
    };
    flows.sort_by_key(|flow| flow.kind);
    flows
}

fn read_flow<'a>(name: &str, node: &'a Node) -> Option<Flow<'a>> {
    let kind = match name {
        "authorizationCode" | "accessCode" => FlowKind::AuthorizationCode,
        "clientCredentials" | "application" => FlowKind::ClientCredentials,
        "password" => FlowKind::Password,
        "implicit" => FlowKind::Implicit,
        "deviceAuthorization" => FlowKind::Device,
        _ => return None,
    };
    let scopes = node.get("scopes").map(Node::entries).unwrap_or_default();
    Some(Flow {
        kind,
        auth_url: node.string("authorizationUrl"),
        device_url: node.string("deviceAuthorizationUrl"),
        token_url: node.string("tokenUrl"),
        refresh_url: node.string("refreshUrl"),
        scopes: scopes.iter().map(|(name, _)| &**name).collect(),
    })
}
