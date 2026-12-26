//! Đổi một cách xác thực của đặc tả thành phần xác thực của app. Mọi giá trị bí mật đều trỏ tới biến chờ
//! người dùng điền.

use s1post_store::{AuthDoc, VariableDoc};
use serde_json::{Map, Value};

use super::{Builder, auth::Access, variables};
use crate::model::{Flow, FlowKind, Place, Scheme};

impl<'a> Builder<'_, 'a> {
    pub(super) fn auth(
        &mut self,
        name: &'a str,
        scheme: &Scheme<'a>,
        access: &mut Access,
    ) -> AuthDoc {
        if !matches!(scheme, Scheme::ApiKey { .. }) {
            access.covers.push((Place::Header, "Authorization".into()));
        }
        match scheme {
            Scheme::Basic | Scheme::Digest => {
                let username = self.plain(name, "username");
                let password = self.secret(name, "password");
                let which = if *scheme == Scheme::Basic {
                    "basic"
                } else {
                    "digest"
                };
                kind(which, [("username", username), ("password", password)])
            }
            Scheme::Bearer => kind("bearer", [("token", self.secret(name, "token"))]),
            Scheme::Http(word) => {
                let token = self.secret(name, "token");
                let value = format!("{word} {token}").trim().to_owned();
                kind(
                    "apikey",
                    [
                        ("key", "Authorization".into()),
                        ("value", value),
                        ("in", "header".into()),
                    ],
                )
            }
            Scheme::OpenId { url } => {
                self.notes.add(
                    "",
                    format!(
                        "Cách xác thực {name} dùng OpenID Connect, thông tin ở {}. Lấy token rồi điền \
                         vào biến của collection",
                        self.beside_server(url)
                    ),
                );
                kind("bearer", [("token", self.secret(name, "token"))])
            }
            Scheme::ApiKey {
                name: key,
                place: Place::Cookie,
            } => {
                self.cookie(key, name, access);
                kind("none", [])
            }
            Scheme::ApiKey { name: key, place } => {
                let place = if *place == Place::Query {
                    "query"
                } else {
                    "header"
                };
                kind(
                    "apikey",
                    [
                        ("key", (*key).to_owned()),
                        ("value", self.key(name)),
                        ("in", place.to_owned()),
                    ],
                )
            }
            Scheme::OAuth(flows) => self.oauth(name, flows),
            Scheme::OAuth1 => kind(
                "oauth1",
                [
                    ("consumerKey", self.plain(name, "consumerKey")),
                    ("consumerSecret", self.secret(name, "consumerSecret")),
                    ("token", self.secret(name, "accessToken")),
                    ("tokenSecret", self.secret(name, "tokenSecret")),
                ],
            ),
            Scheme::ClientCertificate | Scheme::Unknown(_) => kind("none", []),
        }
    }

    pub(super) fn cookie(&mut self, cookie: &str, scheme: &str, access: &mut Access) {
        let value = self.key(scheme);
        access
            .cookies
            .push((cookie.to_owned(), value, String::new()));
    }

    fn oauth(&mut self, name: &'a str, flows: &[Flow<'a>]) -> AuthDoc {
        let token = self.secret(name, "accessToken");
        let mut params = vec![
            ("accessToken", token),
            ("addTokenTo", "header".to_owned()),
            ("headerPrefix", "Bearer".to_owned()),
        ];
        let Some(flow) = flows.first() else {
            return kind("oauth2", params);
        };
        if flows.len() > 1 {
            let others: Vec<&str> = flows[1..].iter().map(|flow| flow_name(flow.kind)).collect();
            self.notes.add(
                "",
                format!(
                    "OAuth 2.0 ({name}) có nhiều cách lấy token. Đang dùng {}, ngoài ra còn {}",
                    flow_name(flow.kind),
                    others.join(", ")
                ),
            );
        }
        params.push(("grant_type", grant(flow.kind).to_owned()));
        for (key, url) in [
            ("authUrl", flow.auth_url),
            ("accessTokenUrl", flow.token_url),
            ("refreshTokenUrl", flow.refresh_url),
        ] {
            if !url.is_empty() {
                params.push((key, self.beside_server(url)));
            }
        }
        params.push(("clientId", self.plain(name, "clientId")));
        if flow.kind != FlowKind::Implicit {
            params.push(("clientSecret", self.secret(name, "clientSecret")));
        }
        if flow.kind == FlowKind::Password {
            params.push(("username", self.plain(name, "username")));
            params.push(("password", self.secret(name, "password")));
        }
        let needed = self
            .shared
            .scopes
            .get(name)
            .filter(|scopes| !scopes.is_empty());
        let scopes = needed.unwrap_or(&flow.scopes);
        if !scopes.is_empty() {
            params.push(("scope", scopes.join(" ")));
        }
        kind("oauth2", params)
    }

    pub(super) fn key(&mut self, scheme: &str) -> String {
        self.secret(scheme, "apiKey")
    }

    fn secret(&mut self, scheme: &str, role: &str) -> String {
        let known = self.api.schemes.iter().find(|one| one.name == scheme);
        let description = known.map_or("", |one| one.description);
        self.token(scheme, role, variables::secret(description))
    }

    fn plain(&mut self, scheme: &str, role: &str) -> String {
        self.token(scheme, role, variables::plain("", ""))
    }

    fn token(&mut self, scheme: &str, role: &str, new: VariableDoc) -> String {
        let owner = format!("auth {scheme} {role}");
        let suffix = variables::pascal(scheme);
        let name = self.variables.claim(&owner, role, &suffix, new);
        format!("{{{{{name}}}}}")
    }
}

pub(super) fn kind<'k>(name: &str, params: impl IntoIterator<Item = (&'k str, String)>) -> AuthDoc {
    let params = params.into_iter();
    AuthDoc {
        kind: name.to_owned(),
        params: params
            .map(|(key, value)| (key.to_owned(), Value::String(value)))
            .collect::<Map<_, _>>(),
    }
}

fn grant(kind: FlowKind) -> &'static str {
    match kind {
        FlowKind::AuthorizationCode => "authorization_code",
        FlowKind::ClientCredentials => "client_credentials",
        FlowKind::Password => "password_credentials",
        FlowKind::Implicit => "implicit",
        FlowKind::Device => "device_code",
    }
}

fn flow_name(kind: FlowKind) -> &'static str {
    match kind {
        FlowKind::AuthorizationCode => "Authorization Code",
        FlowKind::ClientCredentials => "Client Credentials",
        FlowKind::Password => "Password",
        FlowKind::Implicit => "Implicit",
        FlowKind::Device => "Device Code",
    }
}
