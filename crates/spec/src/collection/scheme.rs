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
            Scheme::OpenId { url } => self.open_id(name, url),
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
        let Some(flow) = flows.first() else {
            // Không biết lấy token ở đâu thì chỉ còn cách dán vào.
            let token = self.secret(name, "accessToken");
            return oauth2([("accessToken", token)]);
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
        let mut params = vec![("grant_type", grant(flow.kind).to_owned())];
        for (key, url) in [
            ("authUrl", flow.auth_url),
            ("deviceAuthUrl", flow.device_url),
            ("accessTokenUrl", flow.token_url),
            ("refreshTokenUrl", flow.refresh_url),
        ] {
            if !url.is_empty() {
                params.push((key, self.beside_server(url)));
            }
        }
        params.push(("clientId", self.client(name)));
        if flow.kind != FlowKind::Implicit {
            params.push(("clientSecret", self.secret(name, "clientSecret")));
        }
        if flow.kind == FlowKind::Password {
            params.push(("username", self.plain(name, "username")));
            params.push(("password", self.secret(name, "password")));
        }
        let mut scopes = self.needed_scopes(name);
        if scopes.is_empty() {
            scopes.clone_from(&flow.scopes);
        }
        if !scopes.is_empty() {
            params.push(("scope", scopes.join(" ")));
        }
        oauth2(params)
    }

    /// Đặc tả chỉ cho địa chỉ cấu hình của nhà cung cấp, các địa chỉ đăng nhập nằm trong đó.
    fn open_id(&mut self, name: &'a str, url: &str) -> AuthDoc {
        let address = self.beside_server(url);
        self.notes.add(
            "",
            format!(
                "Cách xác thực {name} dùng OpenID Connect. Ở mục xác thực, bấm Đọc cấu hình để lấy các \
                 địa chỉ đăng nhập từ {address}"
            ),
        );
        let mut scopes = self.needed_scopes(name);
        if !scopes.contains(&"openid") {
            scopes.insert(0, "openid");
        }
        oauth2([
            ("grant_type", "authorization_code_with_pkce".to_owned()),
            ("authUrl", address),
            ("clientId", self.client(name)),
            ("clientSecret", self.secret(name, "clientSecret")),
            ("scope", scopes.join(" ")),
        ])
    }

    /// Quyền mà các operation cần tới.
    fn needed_scopes(&self, name: &str) -> Vec<&'a str> {
        let known = self.shared.scopes.get(name);
        known.cloned().unwrap_or_default()
    }

    pub(super) fn key(&mut self, scheme: &str) -> String {
        self.secret(scheme, "apiKey")
    }

    fn secret(&mut self, scheme: &str, role: &str) -> String {
        self.token(scheme, role, variables::secret(self.about(scheme)))
    }

    /// Mô tả của cách xác thực thường nói đăng ký app ở đâu.
    fn client(&mut self, scheme: &str) -> String {
        self.token(scheme, "clientId", variables::plain("", self.about(scheme)))
    }

    fn about(&self, scheme: &str) -> &'a str {
        let known = self.api.schemes.iter().find(|one| one.name == scheme);
        known.map_or("", |one| one.description)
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

fn oauth2<'k>(params: impl IntoIterator<Item = (&'k str, String)>) -> AuthDoc {
    let place = [
        ("addTokenTo", "header".to_owned()),
        ("headerPrefix", "Bearer".to_owned()),
    ];
    kind("oauth2", place.into_iter().chain(params))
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
