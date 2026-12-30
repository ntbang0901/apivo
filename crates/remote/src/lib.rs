//! A apivo server as seen from the user's machine. Shared by the app and the command line.
//!
//! No redirects and no cookies: the sign-in token only goes to the exact address that was signed in
//! to.

mod address;
mod browser;
mod error;
mod pieces;

use std::{fmt, time::Duration};

use apivo_core::{Body, Headers, Request, Response, WireUrl};
use apivo_http::{Client, SendOptions};
use apivo_sync::{Call, Heard};
use apivo_wire::{
    Answer, Epoch, ErrorCode, ErrorInfo, Feed, Hello, Login, MAX_OPS, Page, Pull, Recalled,
    SignedIn, TokenRequest, WorkspaceInfo,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use url::Url;

pub use address::{Server, address, invite};
pub use browser::Browser;
pub use error::RemoteError;
pub use pieces::{PIECE, Piece};

/// A server that returns more than this is broken.
const MOST_BYTES: u64 = 32 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(30);
/// A connection slower than this per second counts as lost.
const SLOWEST: usize = 64 * 1024;

/// A pack being sent cannot be split again, so its deadline has to follow its size: resending the
/// same pack on the same connection after a timeout would never get it through.
fn time_to_send(body: &[u8]) -> Duration {
    LIMIT + Duration::from_secs((body.len() / SLOWEST) as u64)
}

/// When a full page does not arrive in time, the sync engine asks for a shorter one and is allowed
/// to wait longer for it.
fn time_to_read(pull: &Pull) -> Duration {
    match pull.limit {
        Some(limit) if (limit as usize) < MAX_OPS => LIMIT * 4,
        _ => LIMIT,
    }
}

/// The sign-in token. Never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Only for putting it in the encrypted store.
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

/// Who besides those given a role on it can open a workspace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenTo {
    #[default]
    Nobody,
    TeamEditing,
    TeamReading,
}

impl OpenTo {
    fn body(self) -> Value {
        match self {
            Self::Nobody => json!({ "audience": "invited" }),
            Self::TeamEditing => json!({ "audience": "team", "teamRole": "editor" }),
            Self::TeamReading => json!({ "audience": "team", "teamRole": "viewer" }),
        }
    }

    pub fn of(workspace: &WorkspaceInfo) -> Self {
        match (workspace.audience.as_str(), workspace.team_role.as_str()) {
            ("team", "editor") => Self::TeamEditing,
            ("team", _) => Self::TeamReading,
            _ => Self::Nobody,
        }
    }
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

    /// The session a browser sign-in's code is worth.
    pub async fn token(&self, asked: &TokenRequest) -> Result<SignedIn, RemoteError> {
        self.post("/api/v1/token", asked).await
    }

    pub async fn logout(&self) -> Result<(), RemoteError> {
        let _: Value = self.post("/api/v1/logout", &json!({})).await?;
        Ok(())
    }

    pub async fn workspaces(&self) -> Result<Vec<WorkspaceInfo>, RemoteError> {
        self.get("/api/v1/workspaces").await
    }

    /// `open_to`: who besides the creator can open it, set as it is made.
    pub async fn create_workspace(
        &self,
        name: &str,
        open_to: OpenTo,
    ) -> Result<WorkspaceInfo, RemoteError> {
        let mut new = open_to.body();
        new["name"] = name.into();
        self.post("/api/v1/workspaces", &new).await
    }

    pub async fn workspace(&self, id: &str) -> Result<WorkspaceInfo, RemoteError> {
        self.get(&format!("/api/v1/workspaces/{}", encode(id)))
            .await
    }

    pub async fn open_workspace(
        &self,
        id: &str,
        open_to: OpenTo,
    ) -> Result<WorkspaceInfo, RemoteError> {
        let path = format!("/api/v1/workspaces/{}", encode(id));
        let body = serde_json::to_vec(&open_to.body()).map_err(|_| RemoteError::Broken)?;
        read(&self.send("PATCH", &path, Some(body), LIMIT).await?)
    }

    /// Chooses a password with a one-time code. Nothing changes when `login` is not the code's.
    pub async fn choose_password(
        &self,
        login: &str,
        code: &str,
        password: &str,
    ) -> Result<(), RemoteError> {
        let asked = json!({ "login": login, "token": code, "password": password });
        let _: Value = self.post("/api/v1/password/reset", &asked).await?;
        Ok(())
    }

    /// Asks the server to mail a reset link. It answers the same whoever has the address.
    pub async fn forgot_password(&self, email: &str) -> Result<(), RemoteError> {
        let asked = json!({ "email": email });
        let _: Value = self.post("/api/v1/password/forgot", &asked).await?;
        Ok(())
    }

    /// Spends the code from a reset link.
    pub async fn reset_password(&self, code: &str, password: &str) -> Result<(), RemoteError> {
        let asked = json!({ "token": code, "password": password });
        let _: Value = self.post("/api/v1/password/reset", &asked).await?;
        Ok(())
    }

    pub async fn change_password(&self, old: &str, new: &str) -> Result<(), RemoteError> {
        let asked = json!({ "old": old, "new": new });
        let _: Value = self.post("/api/v1/me/password", &asked).await?;
        Ok(())
    }

    /// Waits up to `wait` for something new. `tag` is the mark of the previous answer.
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

    /// Sends one call of the sync engine. Answers that the engine can handle itself come back as
    /// `Ok`.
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
                let page = self.send("GET", &path, None, time_to_read(pull)).await;
                page.and_then(|page| read::<Page>(&page)).map(Heard::Page)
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
        self.post_within(path, body, Duration::ZERO).await
    }

    /// `work`: how long the server may take over it, besides what the sending takes.
    pub async fn post_within<P: Serialize, R: DeserializeOwned>(
        &self,
        path: &str,
        body: &P,
        work: Duration,
    ) -> Result<R, RemoteError> {
        let body = serde_json::to_vec(body).map_err(|_| RemoteError::Broken)?;
        let limit = time_to_send(&body) + work;
        read(&self.send("POST", path, Some(body), limit).await?)
    }

    pub async fn patch<P: Serialize, R: DeserializeOwned>(
        &self,
        path: &str,
        body: &P,
    ) -> Result<R, RemoteError> {
        let body = serde_json::to_vec(body).map_err(|_| RemoteError::Broken)?;
        read(&self.send("PATCH", path, Some(body), LIMIT).await?)
    }

    pub async fn delete<R: DeserializeOwned>(&self, path: &str) -> Result<R, RemoteError> {
        read(&self.send("DELETE", path, None, LIMIT).await?)
    }

    /// An answer that is not JSON, such as a CSV export.
    pub async fn text(&self, path: &str) -> Result<String, RemoteError> {
        let response = self.send("GET", path, None, LIMIT * 4).await?;
        if response.status != 200 {
            read::<Value>(&response)?;
            return Err(RemoteError::Broken);
        }
        String::from_utf8(response.body.to_vec()).map_err(|_| RemoteError::Broken)
    }

    async fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        limit: Duration,
    ) -> Result<Response, RemoteError> {
        let mut extra = Headers::new();
        extra.push("Accept-Encoding", "gzip");
        self.exchange(method, path, body, extra, limit).await
    }

    async fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        extra: Headers,
        limit: Duration,
    ) -> Result<Response, RemoteError> {
        let mut headers = extra;
        headers.push("Accept", "application/json");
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
    let body: Result<apivo_wire::ErrorBody, _> = serde_json::from_slice(&response.body);
    let Ok(body) = body else {
        // A proxy in between may answer in place of a server that is down.
        return Err(match response.status {
            502..=504 => {
                RemoteError::Offline(format!("the server returned status {}", response.status))
            }
            413 => RemoteError::TooLarge,
            _ => RemoteError::Broken,
        });
    };
    Err(match body.error.code {
        ErrorCode::Unauthorized => RemoteError::NoKey(body.error.message),
        ErrorCode::TooMany => RemoteError::Later(match response.headers.get("retry-after") {
            Some("1") => "too many tries; wait 1 second, then try again".into(),
            Some(seconds) => format!("too many tries; wait {seconds} seconds, then try again"),
            None => body.error.message,
        }),
        ErrorCode::Busy => RemoteError::Later(body.error.message),
        _ => RemoteError::Refused(Box::new(body.error)),
    })
}

/// A refusal the sync engine knows how to carry on from.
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

#[cfg(test)]
mod tests {
    use apivo_core::HttpVersion;

    use super::*;

    fn answer(status: u16, body: &str) -> Response {
        Response {
            status,
            reason: String::new(),
            version: HttpVersion::Http11,
            headers: Headers::new(),
            trailers: Headers::new(),
            body: body.as_bytes().to_vec().into(),
            header_bytes: 0,
            body_bytes: 0,
            decode_error: None,
        }
    }

    #[test]
    fn a_full_pack_gets_enough_time_on_a_slow_line() {
        let full = vec![0; apivo_wire::MAX_PACK_BYTES];
        // 1 Mbit per second.
        assert!(time_to_send(&full).as_secs() as usize * 125_000 > full.len());
        assert_eq!(time_to_send(b"{}"), LIMIT);
    }

    #[test]
    fn being_told_to_wait_is_not_being_offline() {
        let body = r#"{"error":{"code":"tooMany","message":"slow down","requestId":"r"}}"#;
        let mut told = answer(429, body);
        let error = read::<Value>(&told).unwrap_err();
        assert_eq!(error.to_string(), "slow down");
        told.headers.push("retry-after", "7");
        let error = read::<Value>(&told).unwrap_err();
        assert_eq!(
            error.to_string(),
            "too many tries; wait 7 seconds, then try again"
        );
        let body = r#"{"error":{"code":"busy","message":"a moment","requestId":"r"}}"#;
        let error = read::<Value>(&answer(503, body)).unwrap_err();
        assert!(matches!(error, RemoteError::Later(_)), "{error}");
    }

    #[test]
    fn a_proxy_that_refuses_big_uploads_is_named_and_one_without_a_server_is_offline() {
        let nginx = "<html><h1>413 Request Entity Too Large</h1></html>";
        let error = read::<Value>(&answer(413, nginx)).unwrap_err();
        assert!(matches!(error, RemoteError::TooLarge), "{error}");
        let error = read::<Value>(&answer(502, "<html></html>")).unwrap_err();
        assert!(matches!(error, RemoteError::Offline(_)), "{error}");
    }
}
