//! Một server s1post nhìn từ máy người dùng. App và dòng lệnh cùng dùng.
//!
//! Không theo redirect và không dùng cookie: khóa đăng nhập chỉ đi tới đúng địa chỉ đã đăng nhập.

mod address;
mod error;

use std::{fmt, time::Duration};

use s1post_core::{Body, Headers, Request, Response, WireUrl};
use s1post_http::{Client, SendOptions};
use s1post_sync::{Call, Heard};
use s1post_wire::{
    Answer, Epoch, ErrorCode, ErrorInfo, Feed, Hello, Login, Page, Recalled, SignedIn,
    WorkspaceInfo,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use url::Url;

pub use address::{Server, address, invite};
pub use error::RemoteError;

/// Server trả nhiều hơn chừng này là server hỏng.
const MOST_BYTES: u64 = 32 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(30);

/// Khóa đăng nhập. Không bao giờ in ra.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Chỉ để cất vào kho mã hóa.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(***)")
    }
}

#[derive(Clone)]
pub struct Remote {
    client: Client,
    server: Server,
    token: Option<Token>,
}

fn encode(part: &str) -> String {
    url::form_urlencoded::byte_serialize(part.as_bytes()).collect()
}

impl Remote {
    pub fn new(client: Client, server: Server, token: Option<Token>) -> Self {
        Self {
            client,
            server,
            token,
        }
    }

    pub fn server(&self) -> &Server {
        &self.server
    }

    pub async fn hello(&self) -> Result<Hello, RemoteError> {
        let hello: Hello = self.get("/api/v1/hello").await?;
        if hello.api != 1 {
            return Err(RemoteError::Version { server: hello.api });
        }
        Ok(hello)
    }

    pub async fn login(&self, login: &Login) -> Result<SignedIn, RemoteError> {
        self.post("/api/v1/login", login).await
    }

    pub async fn logout(&self) -> Result<(), RemoteError> {
        let _: Value = self.post("/api/v1/logout", &json!({})).await?;
        Ok(())
    }

    pub async fn workspaces(&self) -> Result<Vec<WorkspaceInfo>, RemoteError> {
        self.get("/api/v1/workspaces").await
    }

    pub async fn create_workspace(&self, name: &str) -> Result<WorkspaceInfo, RemoteError> {
        self.post("/api/v1/workspaces", &json!({ "name": name }))
            .await
    }

    /// Chờ tối đa `wait` cho tới khi có gì mới. `tag` là dấu của lần trả lời trước.
    pub async fn changes(&self, tag: &str, wait: Duration) -> Result<Feed, RemoteError> {
        let path = format!(
            "/api/v1/changes?tag={}&wait={}",
            encode(tag),
            wait.as_secs()
        );
        let response = self
            .send("GET", &path, None, wait + Duration::from_secs(10))
            .await?;
        read(&response)
    }

    /// Gửi một lời gọi của máy đồng bộ. Những câu trả lời mà máy đó tự xử được thì là `Ok`.
    pub async fn call(&self, workspace: &str, call: Call) -> Result<Heard, RemoteError> {
        let base = format!("/api/v1/workspaces/{}", encode(workspace));
        let heard = match &call {
            Call::Push(push) => self
                .post::<_, Answer>(&format!("{base}/push"), push)
                .await
                .map(Heard::Answer),
            Call::Pull(pull) => {
                let mut path = format!(
                    "{base}/pull?epoch={}&view={}&after={}",
                    encode(&pull.epoch),
                    encode(&pull.view),
                    pull.after
                );
                if let Some(limit) = pull.limit {
                    path += &format!("&limit={limit}");
                }
                if let Some(began) = pull.began {
                    path += &format!("&began={began}");
                }
                self.get::<Page>(&path).await.map(Heard::Page)
            }
            Call::Chain => self
                .get::<Vec<Epoch>>(&format!("{base}/chain"))
                .await
                .map(Heard::Chain),
            Call::At(at) => self
                .post::<_, Recalled>(&format!("{base}/at"), at)
                .await
                .map(|recalled| Heard::Items(recalled.items)),
        };
        match heard {
            Err(RemoteError::Refused(error)) => refusal(*error),
            heard => heard,
        }
    }

    pub async fn get<R: DeserializeOwned>(&self, path: &str) -> Result<R, RemoteError> {
        read(&self.send("GET", path, None, LIMIT).await?)
    }

    pub async fn post<P: Serialize, R: DeserializeOwned>(
        &self,
        path: &str,
        body: &P,
    ) -> Result<R, RemoteError> {
        let body = serde_json::to_vec(body).map_err(|_| RemoteError::Broken)?;
        read(&self.send("POST", path, Some(body), LIMIT).await?)
    }

    async fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        limit: Duration,
    ) -> Result<Response, RemoteError> {
        let mut headers = Headers::new();
        headers.push("Accept", "application/json");
        headers.push("Accept-Encoding", "gzip");
        headers.push("User-Agent", "api-client");
        if let Some(token) = &self.token {
            headers.push("Authorization", format!("Bearer {}", token.reveal()));
        }
        let mut payload = Body::empty();
        if let Some(body) = body {
            headers.push("Content-Type", "application/json");
            payload.push_bytes(body);
        }
        let request = Request {
            method: method.into(),
            url: self.url(path)?,
            headers,
            body: payload,
        };
        let options = SendOptions {
            timeout: Some(limit),
            follow_redirects: false,
            use_cookies: false,
            max_body: Some(MOST_BYTES),
            pin: self.server.pin,
            ..SendOptions::default()
        };
        match self.client.send(request, &options).await {
            Ok(exchange) => Ok(exchange.response().clone()),
            Err(error) => Err(RemoteError::from(error.error)),
        }
    }

    fn url(&self, path: &str) -> Result<WireUrl, RemoteError> {
        let base: &Url = &self.server.address;
        let (path, query) = match path.split_once('?') {
            Some((path, query)) => (path, Some(query.to_owned())),
            None => (path, None),
        };
        let host = base.host_str().ok_or(RemoteError::Broken)?;
        Ok(WireUrl {
            scheme: base.scheme().to_owned(),
            username: None,
            password: None,
            host: host.trim_matches(['[', ']']).to_owned(),
            port: base.port(),
            path: format!("{}{path}", base.path().trim_end_matches('/')),
            query,
            fragment: None,
        })
    }
}

fn read<R: DeserializeOwned>(response: &Response) -> Result<R, RemoteError> {
    if response.status == 200 {
        return serde_json::from_slice(&response.body).map_err(|_| RemoteError::Broken);
    }
    let body: Result<s1post_wire::ErrorBody, _> = serde_json::from_slice(&response.body);
    let Ok(body) = body else {
        // Một proxy ở giữa có thể trả lời thay khi server đang tắt.
        return Err(match response.status {
            502..=504 => RemoteError::Offline(format!(
                "the server answered with status {}",
                response.status
            )),
            _ => RemoteError::Broken,
        });
    };
    Err(match body.error.code {
        ErrorCode::Unauthorized => RemoteError::NoKey(body.error.message),
        ErrorCode::TooMany | ErrorCode::Busy => RemoteError::Offline(body.error.message),
        _ => RemoteError::Refused(Box::new(body.error)),
    })
}

/// Lời từ chối mà máy đồng bộ biết phải làm gì tiếp.
fn refusal(error: ErrorInfo) -> Result<Heard, RemoteError> {
    let detail = error.detail.clone().unwrap_or_default();
    Ok(match error.code {
        ErrorCode::Forked => Heard::Forked,
        ErrorCode::NotFound => Heard::Gone,
        ErrorCode::Resync => Heard::Resync {
            view: detail["view"]
                .as_str()
                .ok_or(RemoteError::Broken)?
                .to_owned(),
            seq: detail["seq"].as_i64().ok_or(RemoteError::Broken)?,
        },
        _ => return Err(RemoteError::Refused(Box::new(error))),
    })
}
