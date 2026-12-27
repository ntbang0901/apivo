//! Đăng nhập AWS IAM Identity Center (tên cũ là AWS SSO) bằng mã thiết bị, rồi đổi lấy khóa tạm.
//!
//! Các bước giống RFC 8628 nhưng mỗi máy phải tự xin một client trước, và mọi ô viết kiểu camelCase.

use std::fmt;

use s1post_core::{APP_NAME, Body, Headers, Request, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{
    DeviceCode, OAuthError, Poll, Token,
    fingerprint::fingerprint,
    jwt::seconds,
    request::{add_query, pair, wire},
    token::fields,
};

/// Quyền tối thiểu để AWS đưa kèm refresh token.
const SCOPE: &str = "sso:account:access";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// Một cổng đăng nhập của AWS.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwsPortal {
    pub start_url: String,
    pub region: String,
    /// Địa chỉ thay cho AWS thật.
    pub endpoint: Option<String>,
}

/// Client AWS cấp riêng cho máy này. Cần nó để làm mới phiên.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registration {
    pub id: String,
    pub secret: String,
    /// Mili giây từ 1970.
    pub expires_at: Option<i64>,
}

/// Khóa tạm của một role.
#[derive(Clone, PartialEq, Eq)]
pub struct AwsKeys {
    pub access_key: String,
    pub secret_key: String,
    pub session_token: String,
    /// Mili giây từ 1970.
    pub expires_at: i64,
}

impl fmt::Debug for Registration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registration").finish_non_exhaustive()
    }
}

impl fmt::Debug for AwsKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwsKeys")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl AwsPortal {
    /// Các profile cùng cổng dùng chung một lần đăng nhập, dù khác tài khoản hay role.
    pub fn fingerprint(&self) -> String {
        let start = self.start_url.trim_end_matches(['/', '#']);
        fingerprint(&json!(["aws_sso", start, self.region]))
    }

    pub fn host(&self) -> &str {
        let (_, rest) = self.start_url.split_once("://").unwrap_or_default();
        rest.split(['/', '?', '#']).next().unwrap_or_default()
    }

    pub fn register_request(&self) -> Result<Request, OAuthError> {
        let ask = json!({ "clientName": APP_NAME, "clientType": "public", "scopes": [SCOPE] });
        self.oidc("client/register", &ask)
    }

    pub fn device_request(&self, client: &Registration) -> Result<Request, OAuthError> {
        let ask = json!({
            "clientId": client.id, "clientSecret": client.secret, "startUrl": self.start_url,
        });
        self.oidc("device_authorization", &ask)
    }

    pub fn poll_request(
        &self,
        client: &Registration,
        code: &DeviceCode,
    ) -> Result<Request, OAuthError> {
        let ask = json!({
            "clientId": client.id, "clientSecret": client.secret, "grantType": DEVICE_GRANT,
            "deviceCode": code.device_code,
        });
        self.oidc("token", &ask)
    }

    pub fn refresh_request(&self, token: &Token) -> Result<Request, OAuthError> {
        let (Some(client), Some(refresh)) = (&token.registration, &token.refresh) else {
            return Err(OAuthError::NeedsLogin);
        };
        let ask = json!({
            "clientId": client.id, "clientSecret": client.secret, "grantType": "refresh_token",
            "refreshToken": refresh,
        });
        self.oidc("token", &ask)
    }

    /// Đổi phiên đăng nhập lấy khóa tạm của một role.
    pub fn keys_request(
        &self,
        account: &str,
        role: &str,
        token: &str,
    ) -> Result<Request, OAuthError> {
        let mut url = wire(&self.url("portal.sso", "federation/credentials")?)?;
        let names = vec![pair("role_name", role), pair("account_id", account)];
        add_query(&mut url, &names);
        let mut headers = Headers::new();
        headers.push("Accept", "application/json");
        headers.push("x-amz-sso_bearer_token", token);
        Ok(Request {
            method: "GET".into(),
            url,
            headers,
            body: Body::empty(),
        })
    }

    fn oidc(&self, path: &str, ask: &Value) -> Result<Request, OAuthError> {
        let mut headers = Headers::new();
        headers.push("Accept", "application/json");
        headers.push("Content-Type", "application/json");
        let mut body = Body::empty();
        body.push_bytes(ask.to_string());
        Ok(Request {
            method: "POST".into(),
            url: wire(&self.url("oidc", path)?)?,
            headers,
            body,
        })
    }

    fn url(&self, service: &str, path: &str) -> Result<String, OAuthError> {
        let is_name = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        if self.region.is_empty() || !self.region.chars().all(is_name) {
            let region = &self.region;
            return Err(OAuthError::Invalid(format!(
                "vùng của cổng đăng nhập AWS viết sai: \"{region}\""
            )));
        }
        let base = match &self.endpoint {
            Some(own) => own.trim_end_matches('/').to_owned(),
            None => {
                let china = if self.region.starts_with("cn-") {
                    ".cn"
                } else {
                    ""
                };
                format!("https://{service}.{}.amazonaws.com{china}", self.region)
            }
        };
        Ok(format!("{base}/{path}"))
    }
}

impl Registration {
    pub fn read(response: &Response) -> Result<Self, OAuthError> {
        let fields = fields(response)?;
        let text = |name: &str| fields.get(name)?.as_str().map(str::to_owned);
        let (Some(id), Some(secret)) = (text("clientId"), text("clientSecret")) else {
            return Err(OAuthError::BadAnswer(
                "AWS không cấp client để đăng nhập. Kiểm tra lại sso_region".into(),
            ));
        };
        let expires_at = fields.get("clientSecretExpiresAt").and_then(seconds);
        Ok(Self {
            id,
            secret,
            expires_at: expires_at.map(|at| at.saturating_mul(1000)),
        })
    }

    pub fn is_alive(&self, now: i64) -> bool {
        self.expires_at.is_none_or(|at| at > now)
    }
}

impl AwsKeys {
    pub fn read(response: &Response) -> Result<Self, OAuthError> {
        let body: Value = serde_json::from_slice(&response.body).unwrap_or_default();
        let keys = &body["roleCredentials"];
        let text = |name: &str| keys[name].as_str().map(str::to_owned);
        if let (Some(access_key), Some(secret_key), Some(session_token)) = (
            text("accessKeyId"),
            text("secretAccessKey"),
            text("sessionToken"),
        ) {
            return Ok(Self {
                access_key,
                secret_key,
                session_token,
                expires_at: keys["expiration"].as_i64().unwrap_or(0),
            });
        }
        let status = response.status;
        let said = body["message"].as_str().or(body["Message"].as_str());
        let why = said.map(|text| format!(": {text}")).unwrap_or_default();
        Err(match status {
            401 => OAuthError::NeedsLogin,
            403 => OAuthError::BadAnswer(format!(
                "AWS không cho dùng role này{why}. Kiểm tra sso_account_id và sso_role_name"
            )),
            _ => OAuthError::BadAnswer(format!("AWS trả mã {status}{why}")),
        })
    }
}

/// Đổi tên các ô của AWS sang tên chuẩn, để phần đọc của OAuth dùng được.
fn standard(response: &Response) -> Response {
    let mut response = response.clone();
    if let Ok(Value::Object(fields)) = serde_json::from_slice(&response.body) {
        let fields: Map<String, Value> = fields
            .into_iter()
            .map(|(name, value)| (snake(&name), value))
            .collect();
        response.body = Value::Object(fields).to_string().into();
    }
    response
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    for letter in name.chars() {
        if letter.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

impl Token {
    /// Câu trả lời của `refresh_request`. AWS không gửi lại client.
    pub fn read_aws(response: &Response, now: i64) -> Result<Self, OAuthError> {
        Self::read(&standard(response), now)
    }
}

impl DeviceCode {
    pub fn read_aws(response: &Response, now: i64) -> Result<Self, OAuthError> {
        Self::read(&standard(response), now)
    }

    pub fn poll_aws(
        response: &Response,
        client: &Registration,
        interval: u64,
        now: i64,
    ) -> Result<Poll, OAuthError> {
        let answer = Self::poll(&standard(response), interval, now)?;
        Ok(match answer {
            Poll::Done(token) => Poll::Done(Token {
                registration: Some(Box::new(client.clone())),
                ..token
            }),
            wait @ Poll::Wait(_) => wait,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{request::tests::body, token::tests::response};

    fn portal(endpoint: Option<&str>) -> AwsPortal {
        AwsPortal {
            start_url: "https://d-1.awsapps.com/start".into(),
            region: "us-east-1".into(),
            endpoint: endpoint.map(str::to_owned),
        }
    }

    fn answer(status: u16, body: Value) -> Response {
        response(status, "application/json", &body.to_string())
    }

    fn client() -> Registration {
        let given = json!({ "clientId": "c", "clientSecret": "s", "clientSecretExpiresAt": 5 });
        Registration::read(&answer(200, given)).unwrap()
    }

    #[test]
    fn walks_through_the_login() {
        let own = portal(None);
        let ask = own.register_request().unwrap();
        assert_eq!(
            ask.url.to_string(),
            "https://oidc.us-east-1.amazonaws.com/client/register"
        );
        assert!(client().is_alive(4999) && !client().is_alive(5000));
        let ask = own.device_request(&client()).unwrap();
        assert_eq!(
            body(&ask),
            r#"{"clientId":"c","clientSecret":"s","startUrl":"https://d-1.awsapps.com/start"}"#
        );
        let given = json!({
            "deviceCode": "d", "userCode": "ABCD-EFGH", "verificationUri": "https://device.sso/",
            "verificationUriComplete": "https://device.sso/?user_code=ABCD-EFGH", "expiresIn": 600,
            "interval": 1,
        });
        let code = DeviceCode::read_aws(&answer(200, given), 0).unwrap();
        assert_eq!((&*code.user_code, code.interval), ("ABCD-EFGH", 1));
        assert!(code.filled_page.is_some());
        let ask = body(&own.poll_request(&client(), &code).unwrap());
        assert!(
            ask.contains(r#""deviceCode":"d""#) && ask.contains(DEVICE_GRANT),
            "{ask}"
        );
        let wait = answer(400, json!({ "error": "authorization_pending" }));
        assert!(matches!(
            DeviceCode::poll_aws(&wait, &client(), 1, 0),
            Ok(Poll::Wait(1))
        ));
        let given = json!({ "accessToken": "a", "expiresIn": 60, "refreshToken": "r", "tokenType": "Bearer" });
        let Ok(Poll::Done(token)) = DeviceCode::poll_aws(&answer(200, given), &client(), 1, 0)
        else {
            panic!("phải có token");
        };
        assert_eq!((&*token.access, token.expires_at), ("a", Some(60_000)));
        let ask = body(&own.refresh_request(&token).unwrap());
        assert!(ask.contains(r#""refreshToken":"r""#), "{ask}");
        let renewed = Token::read_aws(&answer(200, json!({ "accessToken": "b" })), 0).unwrap();
        assert_eq!(
            token.renewed(renewed).registration,
            Some(Box::new(client()))
        );
        assert_eq!(
            own.refresh_request(&Token::default()).unwrap_err(),
            OAuthError::NeedsLogin
        );
    }

    #[test]
    fn trades_the_session_for_keys_of_a_role() {
        let ask = portal(None)
            .keys_request("123", "Chỉ đọc", "bí-mật")
            .unwrap();
        assert_eq!(
            ask.url.to_string(),
            "https://portal.sso.us-east-1.amazonaws.com/federation/credentials?role_name=Ch%E1%BB%89+%C4%91%E1%BB%8Dc&account_id=123"
        );
        assert_eq!(ask.headers.get("x-amz-sso_bearer_token"), Some("bí-mật"));
        let given = json!({ "roleCredentials": {
            "accessKeyId": "ASIA", "secretAccessKey": "s", "sessionToken": "t", "expiration": 9,
        } });
        let keys = AwsKeys::read(&answer(200, given)).unwrap();
        assert_eq!((&*keys.access_key, keys.expires_at), ("ASIA", 9));
        assert!(!format!("{keys:?}").contains("ASIA"));
        let refused = |status| AwsKeys::read(&answer(status, json!({ "message": "No access" })));
        assert_eq!(refused(401).unwrap_err(), OAuthError::NeedsLogin);
        let error = refused(403).unwrap_err().to_string();
        assert!(
            error.contains("không cho dùng role này: No access"),
            "{error}"
        );
    }

    #[test]
    fn follows_the_region_and_an_own_endpoint() {
        let url = |portal: &AwsPortal| portal.register_request().map(|ask| ask.url.to_string());
        let own = portal(Some("http://localhost:4566/"));
        assert_eq!(url(&own).unwrap(), "http://localhost:4566/client/register");
        let china = AwsPortal {
            region: "cn-north-1".into(),
            ..portal(None)
        };
        assert!(
            url(&china)
                .unwrap()
                .starts_with("https://oidc.cn-north-1.amazonaws.com.cn/")
        );
        // Tên vùng nằm trong tên miền, nên chữ lạ sẽ đưa secret tới nơi khác.
        let odd = AwsPortal {
            region: "x.example.com/".into(),
            ..portal(None)
        };
        assert!(url(&odd).is_err());
        assert_eq!(own.host(), "d-1.awsapps.com");
        assert_eq!(own.fingerprint(), portal(None).fingerprint());
    }
}
