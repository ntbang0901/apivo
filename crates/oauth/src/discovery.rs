//! Fills in the addresses from the provider's `.well-known/openid-configuration`.

use s1post_core::{Headers, Request, Response};
use serde_json::Value;

use crate::{OAuthError, request::wire};

const OPENID: &str = "/.well-known/openid-configuration";
const OAUTH: &str = "/.well-known/oauth-authorization-server";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Provider {
    pub issuer: Option<String>,
    pub auth_url: Option<String>,
    pub token_url: Option<String>,
    pub device_url: Option<String>,
    pub scopes: Vec<String>,
    /// The server only takes client credentials in the body.
    pub wants_client_in_body: bool,
}

/// Users often paste the provider's base address, so the rest is added for them.
pub fn discovery_url(text: &str) -> String {
    let text = text.trim();
    if text.contains("/.well-known/") {
        return text.to_owned();
    }
    let base = text.split(['?', '#']).next().unwrap_or_default();
    format!("{}{OPENID}", base.trim_end_matches('/'))
}

impl Provider {
    pub fn request(url: &str) -> Result<Request, OAuthError> {
        let mut headers = Headers::new();
        headers.push("Accept", "application/json");
        Ok(Request {
            method: "GET".into(),
            url: wire(&discovery_url(url))?,
            headers,
            body: Default::default(),
        })
    }

    pub fn read(response: &Response) -> Result<Self, OAuthError> {
        let body: Value = serde_json::from_slice(&response.body).unwrap_or_default();
        let text = |name: &str| body.get(name)?.as_str().map(str::to_owned);
        let list = |name: &str| -> Vec<String> {
            let items = body
                .get(name)
                .and_then(Value::as_array)
                .into_iter()
                .flatten();
            items.filter_map(Value::as_str).map(str::to_owned).collect()
        };
        let found = Self {
            issuer: text("issuer"),
            auth_url: text("authorization_endpoint"),
            token_url: text("token_endpoint"),
            device_url: text("device_authorization_endpoint"),
            scopes: list("scopes_supported"),
            wants_client_in_body: {
                let ways = list("token_endpoint_auth_methods_supported");
                let has = |way: &str| ways.iter().any(|own| own == way);
                has("client_secret_post") && !has("client_secret_basic")
            },
        };
        if response.status != 200 || (found.auth_url.is_none() && found.token_url.is_none()) {
            return Err(OAuthError::BadAnswer(format!(
                "could not read the provider metadata at this address (status {}). The right address usually ends \
                 with {OPENID} or {OAUTH}",
                response.status
            )));
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::token::tests::response;

    #[test]
    fn completes_the_address_people_paste() {
        let full = "https://a.vn/realms/x/.well-known/openid-configuration";
        for text in [
            "https://a.vn/realms/x",
            " https://a.vn/realms/x/ ",
            "https://a.vn/realms/x?a#b",
            full,
        ] {
            assert_eq!(discovery_url(text), full);
        }
    }

    #[test]
    fn reads_the_addresses() {
        let body = json!({
            "issuer": "https://a.vn", "authorization_endpoint": "https://a.vn/l", "token_endpoint": "https://a.vn/t",
            "scopes_supported": ["openid", 1, "email"],
            "token_endpoint_auth_methods_supported": ["client_secret_post"],
        });
        let found = Provider::read(&response(200, "application/json", &body.to_string())).unwrap();
        assert_eq!(found.token_url.as_deref(), Some("https://a.vn/t"));
        assert_eq!(found.scopes, ["openid", "email"]);
        assert!(found.wants_client_in_body && found.device_url.is_none());
        assert!(Provider::read(&response(404, "text/html", "<p>")).is_err());
        assert!(Provider::read(&response(200, "application/json", "[]")).is_err());
    }
}
