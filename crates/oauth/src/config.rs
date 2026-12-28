use std::fmt;

use s1post_core::{Auth, value_to_text};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Challenge, OAuthError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grant {
    AuthorizationCode,
    AuthorizationCodePkce,
    Implicit,
    Password,
    ClientCredentials,
    DeviceCode,
}

impl Grant {
    /// The name written in `grant_type` of the file.
    pub fn read(name: &str) -> Option<Self> {
        Some(match name {
            "authorization_code" => Self::AuthorizationCode,
            "authorization_code_with_pkce" => Self::AuthorizationCodePkce,
            "implicit" => Self::Implicit,
            "password_credentials" | "password" => Self::Password,
            "client_credentials" => Self::ClientCredentials,
            "device_code" => Self::DeviceCode,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::AuthorizationCode => "authorization_code",
            Self::AuthorizationCodePkce => "authorization_code_with_pkce",
            Self::Implicit => "implicit",
            Self::Password => "password_credentials",
            Self::ClientCredentials => "client_credentials",
            Self::DeviceCode => "device_code",
        }
    }

    /// Someone has to sign in, so it cannot be done on its own at send time.
    pub fn needs_person(self) -> bool {
        !matches!(self, Self::Password | Self::ClientCredentials)
    }

    /// Whether this grant uses the parameter `name`. Imported files often carry fields of other grants.
    pub fn uses(self, name: &str) -> bool {
        match name {
            "authUrl" | "redirect_uri" | "state" | "authRequestParams" => matches!(
                self,
                Self::AuthorizationCode | Self::AuthorizationCodePkce | Self::Implicit
            ),
            "code_verifier" | "challengeAlgorithm" => self == Self::AuthorizationCodePkce,
            "deviceAuthUrl" => self == Self::DeviceCode,
            "username" | "password" => self == Self::Password,
            "accessTokenUrl"
            | "clientSecret"
            | "client_authentication"
            | "tokenRequestParams"
            | "refreshTokenUrl"
            | "refreshRequestParams" => self != Self::Implicit,
            "accessToken" => false,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientAuth {
    Header,
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Body,
    Url,
    Header,
}

/// Parameters the user adds to one step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraParam {
    pub name: String,
    pub value: String,
    pub place: Place,
}

/// How to get a token, read from the parameters of the `oauth2` type. Parameter names follow the Postman
/// format, so imported collections work right away.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub grant: Grant,
    /// The name the user gives the token.
    pub token_name: Option<String>,
    pub auth_url: Option<String>,
    pub token_url: Option<String>,
    /// Empty means `token_url`.
    pub refresh_url: Option<String>,
    pub device_url: Option<String>,
    pub redirect_uri: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub client_auth: ClientAuth,
    pub username: Option<String>,
    pub password: Option<String>,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub audience: Option<String>,
    pub resource: Option<String>,
    pub challenge: Challenge,
    pub code_verifier: Option<String>,
    pub auth_params: Vec<ExtraParam>,
    pub token_params: Vec<ExtraParam>,
    pub refresh_params: Vec<ExtraParam>,
    /// Send the ID token instead of the access token.
    pub uses_id_token: bool,
    pub auto_refresh: bool,
    /// On a 401, get another token and send once more.
    pub retry_on_401: bool,
}

impl Config {
    /// `None` when the request only uses a pasted token.
    pub fn read(auth: &Auth) -> Result<Option<Self>, OAuthError> {
        let text = |name: &str| filled(auth, name);
        let Some(grant) = text("grant_type") else {
            return Ok(None);
        };
        let grant = Grant::read(&grant)
            .ok_or_else(|| OAuthError::Invalid(format!("unknown grant type \"{grant}\"")))?;
        let on_unless_off = |name: &str| !auth.params.contains_key(name) || auth.flag(name);
        Ok(Some(Self {
            grant,
            token_name: text("tokenName"),
            auth_url: text("authUrl"),
            token_url: text("accessTokenUrl"),
            refresh_url: text("refreshTokenUrl"),
            device_url: text("deviceAuthUrl"),
            redirect_uri: text("redirect_uri"),
            client_id: text("clientId"),
            client_secret: text("clientSecret"),
            client_auth: match text("client_authentication").as_deref() {
                Some("body") => ClientAuth::Body,
                _ => ClientAuth::Header,
            },
            username: text("username"),
            // Whitespace at both ends may be part of the password.
            password: auth.text("password").filter(|text| !text.is_empty()),
            scope: text("scope"),
            state: text("state"),
            audience: text("audience"),
            resource: text("resource"),
            challenge: match text("challengeAlgorithm").as_deref() {
                Some("plain") => Challenge::Plain,
                _ => Challenge::S256,
            },
            code_verifier: text("code_verifier"),
            auth_params: extras(auth, "authRequestParams", Place::Url),
            token_params: extras(auth, "tokenRequestParams", Place::Body),
            refresh_params: extras(auth, "refreshRequestParams", Place::Body),
            uses_id_token: text("useTokenType").as_deref() == Some("id_token"),
            auto_refresh: on_unless_off("autoRefresh"),
            retry_on_401: !auth.flag("disableRetryRequest"),
        }))
    }

    /// Checked before opening the browser, so the user does not learn after signing in that something is missing.
    pub fn check(&self) -> Result<(), OAuthError> {
        use Grant as G;
        let need = |field: &Option<String>, name| match field {
            Some(_) => Ok(()),
            None => Err(OAuthError::Missing(name)),
        };
        if matches!(
            self.grant,
            G::AuthorizationCode | G::AuthorizationCodePkce | G::Implicit
        ) {
            need(&self.auth_url, "Auth URL")?;
        }
        if self.grant == G::DeviceCode {
            need(&self.device_url, "device authorization URL")?;
        }
        if self.grant != G::Implicit {
            need(&self.token_url, "access token URL")?;
        }
        if self.grant == G::Password {
            need(&self.username, "username")?;
        } else {
            need(&self.client_id, "Client ID")?;
        }
        Ok(())
    }
}

/// Prints no values, because any field may hold a secret.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("grant", &self.grant)
            .finish_non_exhaustive()
    }
}

fn filled(auth: &Auth, name: &str) -> Option<String> {
    let text = auth.text(name)?.trim().to_owned();
    Some(text).filter(|text| !text.is_empty())
}

fn extras(auth: &Auth, name: &str, usual: Place) -> Vec<ExtraParam> {
    let rows = auth.params.get(name).and_then(Value::as_array);
    let rows = rows.into_iter().flatten().filter_map(Value::as_object);
    rows.filter_map(|row| extra(row, usual)).collect()
}

fn extra(row: &Map<String, Value>, usual: Place) -> Option<ExtraParam> {
    if row.get("enabled") == Some(&Value::Bool(false)) {
        return None;
    }
    let name = value_to_text(row.get("key")?).trim().to_owned();
    let value = row.get("value").filter(|value| !value.is_null());
    Some(ExtraParam {
        value: value.map(value_to_text).unwrap_or_default(),
        place: match row.get("send_as").and_then(Value::as_str) {
            Some("request_body") => Place::Body,
            Some("request_url") => Place::Url,
            Some("request_header") => Place::Header,
            _ => usual,
        },
        name,
    })
    .filter(|param| !param.name.is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(params: Value) -> Result<Option<Config>, OAuthError> {
        let params = params.as_object().cloned().unwrap();
        Config::read(&Auth {
            kind: "oauth2".into(),
            params,
        })
    }

    #[test]
    fn a_pasted_token_needs_no_config() {
        assert!(read(json!({ "accessToken": "x" })).unwrap().is_none());
        assert!(read(json!({ "grant_type": "" })).unwrap().is_none());
        let error = read(json!({ "grant_type": "lạ" })).unwrap_err();
        assert!(error.to_string().contains("\"lạ\""));
    }

    #[test]
    fn each_grant_ignores_the_fields_of_the_others() {
        let used = |grant: Grant, names: &[&str]| -> Vec<String> {
            let names = names.iter().filter(|name| grant.uses(name));
            names.map(|name| (*name).to_owned()).collect()
        };
        let names = [
            "authUrl",
            "accessTokenUrl",
            "deviceAuthUrl",
            "password",
            "clientId",
        ];
        assert_eq!(
            used(Grant::ClientCredentials, &names),
            ["accessTokenUrl", "clientId"]
        );
        assert_eq!(used(Grant::Implicit, &names), ["authUrl", "clientId"]);
        assert_eq!(
            used(Grant::DeviceCode, &names),
            ["accessTokenUrl", "deviceAuthUrl", "clientId"]
        );
    }

    #[test]
    fn reads_the_names_used_in_collection_files() {
        let config = read(json!({
            "grant_type": "authorization_code_with_pkce",
            "clientId": " app ",
            "clientSecret": 12,
            "client_authentication": "body",
            "challengeAlgorithm": "plain",
            "autoRefresh": false,
            "useTokenType": "id_token",
            "tokenRequestParams": [
                { "key": "a", "value": "1", "enabled": true, "send_as": "request_header" },
                { "key": "b", "value": 2, "send_as": "request_url" },
                { "key": "tắt", "value": "3", "enabled": false },
                { "key": "", "value": "4" },
                { "key": "c" },
                "rác",
            ],
        }));
        let config = config.unwrap().unwrap();
        assert_eq!(config.grant, Grant::AuthorizationCodePkce);
        assert_eq!(config.client_id.as_deref(), Some("app"));
        assert_eq!(config.client_secret.as_deref(), Some("12"));
        assert_eq!(config.client_auth, ClientAuth::Body);
        assert_eq!(config.challenge, Challenge::Plain);
        assert!(!config.auto_refresh && config.uses_id_token && config.retry_on_401);
        let places: Vec<_> = config
            .token_params
            .iter()
            .map(|p| (&*p.name, &*p.value, p.place))
            .collect();
        assert_eq!(
            places,
            [
                ("a", "1", Place::Header),
                ("b", "2", Place::Url),
                ("c", "", Place::Body)
            ]
        );
    }

    #[test]
    fn says_which_field_is_still_empty() {
        let missing = |params: Value| {
            read(params)
                .unwrap()
                .unwrap()
                .check()
                .unwrap_err()
                .to_string()
        };
        assert_eq!(
            missing(json!({ "grant_type": "implicit" })),
            "missing Auth URL"
        );
        assert_eq!(
            missing(
                json!({ "grant_type": "client_credentials", "accessTokenUrl": "https://a.vn" })
            ),
            "missing Client ID"
        );
        assert_eq!(
            missing(json!({ "grant_type": "password", "accessTokenUrl": "https://a.vn" })),
            "missing username"
        );
        assert_eq!(
            missing(json!({ "grant_type": "device_code" })),
            "missing device authorization URL"
        );
    }

    #[test]
    fn debug_never_shows_a_value() {
        let config = read(json!({ "grant_type": "implicit", "clientSecret": "rat-kin" }));
        assert!(!format!("{config:?}").contains("rat-kin"));
    }
}
