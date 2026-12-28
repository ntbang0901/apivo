//! Requests of the steps that talk to the server directly: code exchange, token, refresh, device code.

use base64::{Engine, prelude::BASE64_STANDARD};
use percent_encoding::percent_decode_str;
use s1post_core::{Body, Headers, Request, WireUrl};
use s1post_model::{Encoding, UrlDef};

use crate::{
    ClientAuth, Config, ExtraParam, Grant, OAuthError, Place, Token,
    form::{self, Pairs},
};

impl Config {
    /// Exchanges the code from the sign-in page for a token.
    pub fn code_request(
        &self,
        code: &str,
        redirect_uri: &str,
        verifier: Option<&str>,
    ) -> Result<Request, OAuthError> {
        let mut pairs = vec![
            pair("grant_type", "authorization_code"),
            pair("code", code),
            pair("redirect_uri", redirect_uri),
        ];
        pairs.extend(verifier.map(|verifier| pair("code_verifier", verifier)));
        self.token_request(pairs)
    }

    /// Gets a token with nobody signing in. Other grants return [`OAuthError::NeedsLogin`].
    pub fn direct_request(&self) -> Result<Request, OAuthError> {
        self.check()?;
        let mut pairs = match self.grant {
            Grant::ClientCredentials => vec![pair("grant_type", "client_credentials")],
            Grant::Password => vec![
                pair("grant_type", "password"),
                pair("username", self.username.as_deref().unwrap_or_default()),
                pair("password", self.password.as_deref().unwrap_or_default()),
            ],
            _ => return Err(OAuthError::NeedsLogin),
        };
        self.add_scope(&mut pairs);
        self.token_request(pairs)
    }

    pub fn refresh_request(&self, token: &Token) -> Result<Request, OAuthError> {
        let refresh = token.refresh.as_deref().ok_or(OAuthError::NeedsLogin)?;
        let url = self.refresh_url.as_ref().or(self.token_url.as_ref());
        let pairs = vec![
            pair("grant_type", "refresh_token"),
            pair("refresh_token", refresh),
        ];
        self.build(
            url.ok_or(OAuthError::Missing("access token URL"))?,
            pairs,
            &self.refresh_params,
        )
    }

    pub(crate) fn token_request(&self, mut pairs: Pairs) -> Result<Request, OAuthError> {
        self.add_target(&mut pairs);
        let url = self.token_url.as_ref();
        self.build(
            url.ok_or(OAuthError::Missing("access token URL"))?,
            pairs,
            &self.token_params,
        )
    }

    pub(crate) fn add_scope(&self, pairs: &mut Pairs) {
        pairs.extend(self.scope.as_deref().map(|scope| pair("scope", scope)));
    }

    pub(crate) fn add_target(&self, pairs: &mut Pairs) {
        pairs.extend(self.audience.as_deref().map(|text| pair("audience", text)));
        // RFC 8707 allows several resources, one parameter each.
        let resources = self
            .resource
            .iter()
            .flat_map(|text| text.split_whitespace());
        pairs.extend(resources.map(|text| pair("resource", text)));
    }

    pub(crate) fn build(
        &self,
        url: &str,
        mut pairs: Pairs,
        extra: &[ExtraParam],
    ) -> Result<Request, OAuthError> {
        let mut url = wire(url)?;
        let mut headers = Headers::new();
        headers.push("Accept", "application/json");
        headers.push("Content-Type", "application/x-www-form-urlencoded");
        self.add_client(&mut headers, &mut pairs);
        form::put(&mut pairs, &placed(extra, Place::Body));
        add_query(&mut url, &placed(extra, Place::Url));
        for (name, value) in placed(extra, Place::Header) {
            headers.set(name, value);
        }
        let mut body = Body::empty();
        body.push_bytes(form::encode(&pairs));
        Ok(Request {
            method: "POST".into(),
            url,
            headers,
            body,
        })
    }

    fn add_client(&self, headers: &mut Headers, pairs: &mut Pairs) {
        let Some(id) = self.client_id.as_deref() else {
            return;
        };
        match (self.client_auth, self.client_secret.as_deref()) {
            (ClientAuth::Header, Some(secret)) => {
                let login = format!("{}:{}", basic_part(id, true), basic_part(secret, false));
                let login = BASE64_STANDARD.encode(login);
                headers.push("Authorization", format!("Basic {login}"));
            }
            // A public client has no secret, so there is nothing to authenticate with; only send the id.
            (_, secret) => {
                // The device code step already wrote the id, and the standard forbids a parameter twice.
                pairs.retain(|(name, _)| name != "client_id");
                pairs.push(pair("client_id", id));
                pairs.extend(secret.map(|secret| pair("client_secret", secret)));
            }
        }
    }
}

/// RFC 6749 section 2.3.1 asks for encoding before joining, but many servers do not decode. So encode only when
/// there is a character that a compliant server would surely misread otherwise.
fn basic_part(text: &str, is_id: bool) -> String {
    let is_unsafe = |c: char| matches!(c, '%' | '+') || !c.is_ascii() || is_id && c == ':';
    if text.contains(is_unsafe) {
        form::encode_text(text)
    } else {
        text.to_owned()
    }
}

pub(crate) fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

pub(crate) fn placed(extra: &[ExtraParam], place: Place) -> Pairs {
    let here = extra.iter().filter(|param| param.place == place);
    here.map(|param| (param.name.clone(), param.value.clone()))
        .collect()
}

pub(crate) fn wire(url: &str) -> Result<WireUrl, OAuthError> {
    let wire = UrlDef::parse(url).to_wire(Encoding::Standard);
    let wire = wire.map_err(|error| {
        OAuthError::Invalid(format!("the address {url} cannot be used: {error}"))
    })?;
    if !matches!(wire.scheme.as_str(), "http" | "https") {
        return Err(OAuthError::Invalid(format!(
            "the address {url} must start with https:// or http://"
        )));
    }
    Ok(wire)
}

/// Appends after what is there; a same-named parameter is replaced.
pub(crate) fn add_query(url: &mut WireUrl, pairs: &Pairs) {
    if pairs.is_empty() {
        return;
    }
    let old = url.query.take().unwrap_or_default();
    let is_replaced = |part: &&str| {
        let name = part.split('=').next().unwrap_or_default().replace('+', " ");
        let name = percent_decode_str(&name).decode_utf8_lossy();
        pairs.iter().any(|(own, _)| *own == name)
    };
    let mut parts: Vec<&str> = old.split('&').filter(|part| !part.is_empty()).collect();
    parts.retain(|part| !is_replaced(part));
    let added = form::encode(pairs);
    parts.push(&added);
    url.query = Some(parts.join("&"));
}

#[cfg(test)]
pub(crate) mod tests {
    use s1post_core::Auth;
    use serde_json::{Value, json};

    use super::*;

    pub fn config(params: Value) -> Config {
        let params = params.as_object().cloned().unwrap();
        let auth = Auth {
            kind: "oauth2".into(),
            params,
        };
        Config::read(&auth).unwrap().unwrap()
    }

    pub fn body(request: &Request) -> String {
        String::from_utf8(request.body.read_all().unwrap().to_vec()).unwrap()
    }

    fn basic(request: &Request) -> String {
        let header = request.headers.get("Authorization").unwrap();
        let bytes = BASE64_STANDARD
            .decode(header.strip_prefix("Basic ").unwrap())
            .unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn client_credentials_can_go_in_the_header_or_the_body() {
        let base = json!({
            "grant_type": "client_credentials", "accessTokenUrl": "https://a.vn/token",
            "clientId": "app", "clientSecret": "b~i.m-at", "scope": "đọc ghi",
            "audience": "api", "resource": "https://a.vn/1 https://a.vn/2",
        });
        let request = config(base.clone()).direct_request().unwrap();
        assert_eq!(
            (&*request.method, &*request.url.to_string()),
            ("POST", "https://a.vn/token")
        );
        assert_eq!(basic(&request), "app:b~i.m-at");
        assert_eq!(
            body(&request),
            "grant_type=client_credentials&scope=%C4%91%E1%BB%8Dc+ghi&audience=api\
             &resource=https%3A%2F%2Fa.vn%2F1&resource=https%3A%2F%2Fa.vn%2F2"
        );
        let mut inside = base;
        inside["client_authentication"] = "body".into();
        let request = config(inside).direct_request().unwrap();
        assert_eq!(request.headers.get("Authorization"), None);
        assert!(body(&request).ends_with("&client_id=app&client_secret=b%7Ei.m-at"));
    }

    #[test]
    fn letters_that_break_basic_login_are_encoded() {
        let login = |id: &str, secret: &str| {
            let params = json!({
                "grant_type": "client_credentials", "accessTokenUrl": "https://a.vn/t",
                "clientId": id, "clientSecret": secret,
            });
            basic(&config(params).direct_request().unwrap())
        };
        assert_eq!(login("a:b", "c+d/e="), "a%3Ab:c%2Bd%2Fe%3D");
        assert_eq!(login("a", "c:d/e="), "a:c:d/e=");
        assert_eq!(login("a", "mật"), "a:m%E1%BA%ADt");
    }

    #[test]
    fn a_public_client_only_says_its_name() {
        let params = json!({ "grant_type": "authorization_code_with_pkce", "accessTokenUrl": "https://a.vn/t", "clientId": "app" });
        let request = config(params)
            .code_request("m&ã", "http://127.0.0.1:1/callback", Some("v"))
            .unwrap();
        assert_eq!(request.headers.get("Authorization"), None);
        assert_eq!(
            body(&request),
            "grant_type=authorization_code&code=m%26%C3%A3&redirect_uri=http%3A%2F%2F127.0.0.1%3A1%2Fcallback\
             &code_verifier=v&client_id=app"
        );
    }

    #[test]
    fn extra_params_go_where_they_are_told() {
        let params = json!({
            "grant_type": "password", "username": "an", "password": " à ",
            "accessTokenUrl": "https://a.vn/t?tenant=1&x=cu", "refreshTokenUrl": "https://a.vn/r",
            "tokenRequestParams": [
                { "key": "username", "value": "bình", "send_as": "request_body" },
                { "key": "x", "value": "mới", "send_as": "request_url" },
                { "key": "Accept", "value": "*/*", "send_as": "request_header" },
                { "key": "X-Khoa", "value": "k", "send_as": "request_header" },
            ],
            "refreshRequestParams": [{ "key": "scope", "value": "s" }],
        });
        let config = config(params);
        let request = config.direct_request().unwrap();
        assert_eq!(
            request.url.to_string(),
            "https://a.vn/t?tenant=1&x=m%E1%BB%9Bi"
        );
        let sent = form::decode(&body(&request));
        let sent: Vec<_> = sent
            .iter()
            .map(|(name, value)| (&**name, &**value))
            .collect();
        assert_eq!(
            sent,
            [
                ("grant_type", "password"),
                ("password", " à "),
                ("username", "bình")
            ]
        );
        assert_eq!(request.headers.get("accept"), Some("*/*"));
        assert_eq!(request.headers.get("x-khoa"), Some("k"));
        let token = Token {
            refresh: Some("r1".into()),
            ..Token::default()
        };
        let refresh = config.refresh_request(&token).unwrap();
        assert_eq!(refresh.url.to_string(), "https://a.vn/r");
        assert_eq!(
            body(&refresh),
            "grant_type=refresh_token&refresh_token=r1&scope=s"
        );
        assert_eq!(
            config.refresh_request(&Token::default()).unwrap_err(),
            OAuthError::NeedsLogin
        );
    }

    #[test]
    fn kinds_that_need_a_person_say_so() {
        let params =
            json!({ "grant_type": "implicit", "authUrl": "https://a.vn", "clientId": "a" });
        assert_eq!(
            config(params).direct_request().unwrap_err(),
            OAuthError::NeedsLogin
        );
        let bad = json!({ "grant_type": "client_credentials", "accessTokenUrl": "ftp://a.vn", "clientId": "a" });
        assert!(
            config(bad)
                .direct_request()
                .unwrap_err()
                .to_string()
                .contains("ftp://a.vn")
        );
    }
}
