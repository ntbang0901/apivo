//! The browser sign-in step: which address to open, and how to read the address the browser is sent back to.

use serde_json::{Map, Value};

use crate::{
    Config, Grant, OAuthError, Pkce, Token,
    form::{self, Pairs},
    random_text,
    request::{add_query, pair, wire},
    token::provider_error,
};

/// Where the browser returns after signing in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Redirect {
    /// The app listens on this machine. An empty `port` lets the app choose.
    Local {
        host: String,
        port: Option<u16>,
        path: String,
        /// The address as the user wrote it. The provider compares it character by character with the registered one.
        typed: String,
    },
    /// An address elsewhere, which the app cannot listen on.
    Remote(String),
}

impl Redirect {
    pub const PATH: &str = "/callback";

    /// An empty address lets the app take care of it.
    pub fn read(uri: Option<&str>) -> Result<Self, OAuthError> {
        let Some(uri) = uri else {
            return Ok(Self::Local {
                host: "127.0.0.1".into(),
                port: None,
                path: Self::PATH.into(),
                typed: format!("http://127.0.0.1{}", Self::PATH),
            });
        };
        // Mobile apps use addresses like `app:/done`, not http.
        let Ok(url) = url::Url::parse(uri) else {
            return Err(OAuthError::Invalid(format!(
                "the callback URL {uri} is not valid"
            )));
        };
        let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
        let is_here = matches!(host, "localhost" | "127.0.0.1" | "::1");
        if url.scheme() != "http" || !is_here {
            return Ok(Self::Remote(uri.to_owned()));
        }
        Ok(Self::Local {
            host: host.to_owned(),
            // `url` treats :80 as no port.
            port: url
                .port()
                .or_else(|| uri[..authority_end(uri)].ends_with(":80").then_some(80)),
            path: url.path().to_owned(),
            typed: uri.to_owned(),
        })
    }

    /// The address sent to the provider. `port` is the one the app is listening on.
    pub fn uri(&self, port: u16) -> String {
        match self {
            Self::Remote(typed)
            | Self::Local {
                port: Some(_),
                typed,
                ..
            } => typed.clone(),
            Self::Local { typed, .. } => {
                let (front, rest) = typed.split_at(authority_end(typed));
                format!("{front}:{port}{rest}")
            }
        }
    }
}

/// Where the `http://host:port` part ends.
fn authority_end(uri: &str) -> usize {
    let start = uri.find("://").map_or(0, |at| at + 3);
    uri[start..]
        .find(['/', '?', '#'])
        .map_or(uri.len(), |at| start + at)
}

/// A pending sign-in. Each one has its own `state` and verifier.
#[derive(Clone)]
pub struct Authorization {
    /// The address opened in the browser.
    pub url: String,
    pub redirect_uri: String,
    state: String,
    pkce: Option<Pkce>,
}

/// What the browser brings back.
pub enum Answer {
    /// This code still has to be exchanged for a token.
    Code(String),
    Token(Token),
}

impl Authorization {
    pub fn new(config: &Config, redirect_uri: String) -> Result<Self, OAuthError> {
        config.check()?;
        let state = match &config.state {
            Some(state) => state.clone(),
            None => random_text(32)?,
        };
        let pkce = (config.grant == Grant::AuthorizationCodePkce)
            .then(|| Pkce::new(config.challenge, config.code_verifier.as_deref()))
            .transpose()?;
        let mut pairs = vec![
            pair("response_type", response_type(config)),
            pair("client_id", config.client_id.as_deref().unwrap_or_default()),
            pair("redirect_uri", &redirect_uri),
            pair("state", &state),
        ];
        config.add_scope(&mut pairs);
        config.add_target(&mut pairs);
        if let Some(pkce) = &pkce {
            pairs.push(pair("code_challenge", &pkce.challenge()));
            pairs.push(pair("code_challenge_method", pkce.method.name()));
        }
        if config.grant == Grant::Implicit && config.uses_id_token {
            pairs.push(pair("nonce", &random_text(24)?));
        }
        // The browser can only open an address, so extra parameters always go there.
        let extra: Pairs = config
            .auth_params
            .iter()
            .map(|p| (p.name.clone(), p.value.clone()))
            .collect();
        form::put(&mut pairs, &extra);
        // When the user adds `state` themselves, compare with that value.
        let state = extra
            .iter()
            .rev()
            .find(|(name, _)| name == "state")
            .map_or(state, |(_, own)| own.clone());
        let mut url = wire(config.auth_url.as_deref().unwrap_or_default())?;
        add_query(&mut url, &pairs);
        Ok(Self {
            url: url.to_string(),
            redirect_uri,
            state,
            pkce,
        })
    }

    pub fn verifier(&self) -> Option<&str> {
        self.pkce.as_ref().map(|pkce| &*pkce.verifier)
    }

    /// Reads the address the browser was sent to, also when the user pastes it.
    pub fn answer(&self, returned: &str, now: i64) -> Result<Answer, OAuthError> {
        let fields = returned_fields(returned);
        let text = |name: &str| {
            fields
                .get(name)
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
        };
        if text("code")
            .or(text("access_token"))
            .or(text("id_token"))
            .or(text("error"))
            .is_none()
        {
            return Err(OAuthError::Invalid(
                "this address has no authorization code. After signing in, paste the whole address from the browser \
                 bar; the part after ? or # contains code or access_token"
                    .into(),
            ));
        }
        // Checked before anything else: a foreign page can call this address too.
        match text("state") {
            Some(state) if state == self.state => {}
            Some(_) => {
                return Err(OAuthError::Invalid(
                    "the response was rejected because state does not match: it belongs to another sign-in, or \
                     was sent by a foreign page. Sign in again"
                        .into(),
                ));
            }
            None => {
                return Err(OAuthError::Invalid(
                    "the response was rejected because state is missing, so it cannot be tied to this \
                     sign-in. Sign in again and paste the whole address"
                        .into(),
                ));
            }
        }
        if let Some(error) = provider_error(&fields) {
            return Err(OAuthError::Provider(error));
        }
        match text("code") {
            Some(code) => Ok(Answer::Code(code.to_owned())),
            None => Ok(Answer::Token(Token::from_fields(&fields, now))),
        }
    }
}

fn response_type(config: &Config) -> &'static str {
    match config.grant {
        Grant::Implicit if config.uses_id_token => "id_token token",
        Grant::Implicit => "token",
        _ => "code",
    }
}

/// The part after `?` and the part after `#`: Implicit returns the token in the latter.
fn returned_fields(returned: &str) -> Map<String, Value> {
    let returned = returned.trim();
    let (front, fragment) = returned.split_once('#').unwrap_or((returned, ""));
    let query = match front.split_once('?') {
        Some((_, query)) => query,
        None if front.contains("://") => "",
        None => front,
    };
    let pairs = form::decode(query)
        .into_iter()
        .chain(form::decode(fragment));
    pairs
        .map(|(name, value)| (name, Value::String(value)))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::request::tests::config;

    fn start(params: Value) -> Authorization {
        Authorization::new(&config(params), "http://127.0.0.1:9/callback".into()).unwrap()
    }

    fn query(login: &Authorization, name: &str) -> Option<String> {
        let url = url::Url::parse(&login.url).unwrap();
        url.query_pairs()
            .find(|(own, _)| own == name)
            .map(|(_, value)| value.into_owned())
    }

    fn pkce() -> Value {
        json!({
            "grant_type": "authorization_code_with_pkce", "authUrl": "https://a.vn/login?tenant=x",
            "accessTokenUrl": "https://a.vn/t", "clientId": "ứng dụng", "scope": "openid a+b",
            "authRequestParams": [{ "key": "prompt", "value": "login" }, { "key": "scope", "value": "riêng" }],
        })
    }

    #[test]
    fn the_page_to_open_carries_everything() {
        let login = start(pkce());
        let get = |name| query(&login, name).unwrap();
        assert!(login.url.starts_with("https://a.vn/login?tenant=x&"));
        assert_eq!(get("response_type"), "code");
        assert_eq!(get("client_id"), "ứng dụng");
        assert_eq!(get("redirect_uri"), "http://127.0.0.1:9/callback");
        assert_eq!(get("code_challenge_method"), "S256");
        assert_eq!(
            (get("prompt"), get("scope")),
            ("login".into(), "riêng".into())
        );
        assert_eq!(get("code_challenge").len(), 43);
        assert!(!login.url.contains(login.verifier().unwrap()));
        assert_ne!(get("state"), query(&start(pkce()), "state").unwrap());
    }

    #[test]
    fn only_the_answer_to_this_login_is_accepted() {
        let login = start(pkce());
        let state = query(&login, "state").unwrap();
        let back = format!("http://127.0.0.1:9/callback?code=m%C3%A3&state={state}");
        assert!(matches!(login.answer(&back, 0), Ok(Answer::Code(code)) if code == "mã"));
        let pasted = format!("  code=x&state={state}\n");
        assert!(matches!(login.answer(&pasted, 0), Ok(Answer::Code(code)) if code == "x"));
        let refused = |url: &str| login.answer(url, 0).err().unwrap().to_string();
        assert!(
            refused("http://127.0.0.1:9/callback?code=x&state=sai")
                .contains("state does not match")
        );
        assert!(refused("http://127.0.0.1:9/callback?code=x").contains("state is missing"));
        assert!(refused("https://a.vn/").contains("no authorization code"));
        assert!(refused("").contains("no authorization code"));
        let denied = refused(&format!(
            "/callback?error=access_denied&error_description=Kh%C3%B4ng&state={state}"
        ));
        assert!(
            denied.contains("access_denied: Không. Người dùng"),
            "{denied}"
        );
    }

    #[test]
    fn implicit_brings_the_token_in_the_fragment() {
        let login = start(json!({
            "grant_type": "implicit", "authUrl": "https://a.vn/login", "clientId": "a", "state": "cố định",
            "useTokenType": "id_token",
        }));
        assert_eq!(
            query(&login, "response_type").as_deref(),
            Some("id_token token")
        );
        assert!(query(&login, "nonce").is_some());
        let back = "http://127.0.0.1:9/callback#access_token=t&expires_in=60&id_token=i&state=c%E1%BB%91+%C4%91%E1%BB%8Bnh";
        let Ok(Answer::Token(token)) = login.answer(back, 1000) else {
            panic!()
        };
        assert_eq!((&*token.access, token.expires_at), ("t", Some(61_000)));
        assert_eq!(token.id.as_deref(), Some("i"));
    }

    #[test]
    fn knows_which_callbacks_the_app_can_hear() {
        let local = |uri: Option<&str>| Redirect::read(uri).unwrap();
        assert_eq!(local(None).uri(81), "http://127.0.0.1:81/callback");
        assert_eq!(
            local(Some("http://localhost:3000/a/b")),
            Redirect::Local {
                host: "localhost".into(),
                port: Some(3000),
                path: "/a/b".into(),
                typed: "http://localhost:3000/a/b".into(),
            }
        );
        assert_eq!(local(Some("http://[::1]/x")).uri(5), "http://[::1]:5/x");
        for typed in [
            "http://localhost:3000",
            "http://localhost:3000/xong?app=a#b",
            "http://LOCALHOST:80/xong",
        ] {
            assert_eq!(local(Some(typed)).uri(1), typed);
        }
        assert_eq!(
            local(Some("http://localhost?app=a")).uri(5),
            "http://localhost:5?app=a"
        );
        for far in ["https://localhost:3000/", "https://a.vn/xong", "app:/xong"] {
            assert_eq!(local(Some(far)), Redirect::Remote(far.into()));
        }
        assert!(Redirect::read(Some("xong")).is_err());
    }
}
