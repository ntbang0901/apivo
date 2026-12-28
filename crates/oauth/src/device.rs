//! Device code sign-in (RFC 8628): the user types a short code on the provider's page.

use std::fmt;

use s1post_core::{Request, Response};
use serde_json::Value;

use crate::{Config, OAuthError, Token, jwt::seconds, request::pair, token::fields};

/// The interval when the server gives none, per RFC 8628 section 3.2.
const USUAL_INTERVAL: u64 = 5;

#[derive(Clone)]
pub struct DeviceCode {
    /// Secret, only used to ask the server.
    pub device_code: String,
    pub user_code: String,
    pub page: String,
    /// The page with the code already filled in.
    pub filled_page: Option<String>,
    /// Milliseconds since 1970.
    pub expires_at: Option<i64>,
    /// Seconds between two polls.
    pub interval: u64,
}

impl fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCode")
            .field("page", &self.page)
            .finish_non_exhaustive()
    }
}

/// One poll of the server to see whether the user has signed in.
pub enum Poll {
    Done(Token),
    /// Ask again after this many seconds.
    Wait(u64),
}

impl Config {
    pub fn device_request(&self) -> Result<Request, OAuthError> {
        self.check()?;
        // This step always needs client_id in the body, even when the client authenticates with a header.
        let mut pairs = vec![pair(
            "client_id",
            self.client_id.as_deref().unwrap_or_default(),
        )];
        self.add_scope(&mut pairs);
        self.add_target(&mut pairs);
        self.build(
            self.device_url.as_deref().unwrap_or_default(),
            pairs,
            &self.auth_params,
        )
    }

    pub fn poll_request(&self, code: &DeviceCode) -> Result<Request, OAuthError> {
        self.token_request(vec![
            pair("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            pair("device_code", &code.device_code),
        ])
    }
}

impl DeviceCode {
    pub fn read(response: &Response, now: i64) -> Result<Self, OAuthError> {
        let fields = fields(response)?;
        let text = |names: &[&str]| {
            let found = names.iter().find_map(|name| fields.get(*name)?.as_str());
            found.filter(|text| !text.is_empty()).map(str::to_owned)
        };
        let page = text(&["verification_uri", "verification_url"]);
        let (Some(device_code), Some(user_code), Some(page)) =
            (text(&["device_code"]), text(&["user_code"]), page)
        else {
            return Err(OAuthError::BadAnswer(
                "the server returned no device code. Check the device authorization URL".into(),
            ));
        };
        let number = |name: &str| fields.get(name).and_then(seconds).filter(|n| *n > 0);
        Ok(Self {
            device_code,
            user_code,
            page,
            filled_page: text(&["verification_uri_complete", "verification_url_complete"]),
            expires_at: number("expires_in")
                .map(|life| now.saturating_add(life.saturating_mul(1000))),
            interval: number("interval").map_or(USUAL_INTERVAL, i64::unsigned_abs),
        })
    }

    /// `interval` is the one in use; the server may ask for slower polling.
    pub fn poll(response: &Response, interval: u64, now: i64) -> Result<Poll, OAuthError> {
        match Token::read(response, now) {
            Ok(token) => Ok(Poll::Done(token)),
            Err(OAuthError::Provider(error)) => match error.code.as_str() {
                "authorization_pending" => Ok(Poll::Wait(interval)),
                "slow_down" => Ok(Poll::Wait(
                    asked_interval(response).unwrap_or(0).max(interval + 5),
                )),
                _ => Err(OAuthError::Provider(error)),
            },
            Err(error) => Err(error),
        }
    }
}

/// GitHub states the new interval right in its `slow_down` answer.
fn asked_interval(response: &Response) -> Option<u64> {
    let body: Value = serde_json::from_slice(&response.body).ok()?;
    u64::try_from(seconds(body.get("interval")?)?).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        ClientAuth,
        request::tests::{body, config},
        token::tests::response,
    };

    fn json_response(status: u16, body: Value) -> Response {
        response(status, "application/json", &body.to_string())
    }

    fn setup() -> Config {
        config(json!({
            "grant_type": "device_code", "deviceAuthUrl": "https://a.vn/device", "accessTokenUrl": "https://a.vn/t",
            "clientId": "a", "clientSecret": "s", "scope": "đọc",
        }))
    }

    #[test]
    fn asks_for_a_code_then_polls_with_it() {
        let ask = setup().device_request().unwrap();
        assert_eq!(ask.url.to_string(), "https://a.vn/device");
        assert_eq!(body(&ask), "client_id=a&scope=%C4%91%E1%BB%8Dc");
        // RFC 8628 section 3.1: an application with a secret has to authenticate from this step on.
        assert!(ask.headers.contains("Authorization"));
        let inside = Config {
            client_auth: ClientAuth::Body,
            ..setup()
        };
        let public = Config {
            client_secret: None,
            ..setup()
        };
        for (config, expected) in [
            (inside, "&client_id=a&client_secret=s"),
            (public, "&client_id=a"),
        ] {
            let sent = body(&config.device_request().unwrap());
            assert!(sent.ends_with(expected), "{sent}");
            assert_eq!(sent.matches("client_id=").count(), 1, "{sent}");
        }
        let answer = json!({
            "device_code": "d", "user_code": "WDJB-MJHT", "verification_url": "https://a.vn/go",
            "expires_in": 900,
        });
        let code = DeviceCode::read(&json_response(200, answer), 1000).unwrap();
        assert_eq!(
            (&*code.user_code, &*code.page),
            ("WDJB-MJHT", "https://a.vn/go")
        );
        assert_eq!((code.interval, code.expires_at), (5, Some(901_000)));
        let poll = setup().poll_request(&code).unwrap();
        assert_eq!(
            body(&poll),
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&device_code=d"
        );
        assert!(poll.headers.contains("Authorization"));
        assert!(!format!("{code:?}").contains("WDJB"));
    }

    #[test]
    fn keeps_waiting_until_the_person_is_done() {
        let poll = |body: Value| DeviceCode::poll(&json_response(400, body), 5, 0);
        assert!(matches!(
            poll(json!({ "error": "authorization_pending" })),
            Ok(Poll::Wait(5))
        ));
        assert!(matches!(
            poll(json!({ "error": "slow_down" })),
            Ok(Poll::Wait(10))
        ));
        assert!(matches!(
            poll(json!({ "error": "slow_down", "interval": 30 })),
            Ok(Poll::Wait(30))
        ));
        assert!(poll(json!({ "error": "expired_token" })).is_err());
        assert!(poll(json!({ "error": "access_denied" })).is_err());
        let done = DeviceCode::poll(&json_response(200, json!({ "access_token": "t" })), 5, 0);
        assert!(matches!(done, Ok(Poll::Done(token)) if token.access == "t"));
        assert!(DeviceCode::read(&json_response(200, json!({ "a": 1 })), 0).is_err());
    }
}
