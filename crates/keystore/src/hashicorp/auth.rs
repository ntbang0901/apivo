//! Đăng nhập và giữ token của Vault.

use std::fs;

use s1post_core::Response;
use serde_json::{Value, json};

use super::{Vault, body_of};
use crate::{
    HashiCorp, Keeper, PASSWORD, SECRET_ID, Session, Sessions, Status, Store, TOKEN, Trouble,
    TroubleKind, VaultAuth, now, wire::said,
};

/// Phiên sắp hết hạn trong chừng này thì coi như hết, để không gửi một token chết giữa đường.
const MARGIN: i64 = 10_000;

fn is_alive(session: &Session) -> bool {
    session.expires_at.is_none_or(|at| at > now() + MARGIN)
}

/// Còn dưới một phần ba thời hạn.
fn is_ageing(session: &Session) -> bool {
    let Some(until) = session.expires_at else {
        return false;
    };
    let whole = session.more["ttl"].as_i64().unwrap_or(0) * 1000;
    until - now() < whole / 3
}

fn mount<'a>(own: &'a str, usual: &'a str) -> &'a str {
    match own.trim().trim_matches('/') {
        "" => usual,
        own => own,
    }
}

impl Vault<'_> {
    /// Token nằm ngoài phiên đăng nhập: gõ tay hoặc đọc từ file của lệnh `vault`.
    pub(super) fn static_token(&self) -> Option<Result<String, Trouble>> {
        let VaultAuth::Token { from_file } = self.config.auth else {
            return None;
        };
        Some(match from_file {
            false => {
                let typed = self.store.credentials.get(TOKEN).map(str::to_owned);
                typed.ok_or_else(Trouble::sign_in)
            }
            true => token_file(self.keeper).ok_or_else(|| {
                Trouble::missing(
                    "chưa có token trong ~/.vault-token. Chạy \"vault login\" ở terminal rồi thử lại",
                )
            }),
        })
    }

    /// Bỏ phiên đã chết, trừ khi nơi khác vừa đăng nhập lại và thay bằng phiên mới.
    async fn drop_session(&self, dead: &str) {
        let gate = self.keeper.login_lock(&self.store.id);
        let _gate = gate.lock().await;
        let kept = self.keeper.session(self.store, self.sessions);
        if kept.is_some_and(|session| session.token == dead) {
            self.keeper.keep_session(self.store, None, self.sessions);
        }
    }

    /// Token để gọi. Đăng nhập lại được mà không cần người thì tự làm.
    pub(super) async fn token(&self) -> Result<String, Trouble> {
        if let Some(token) = self.static_token() {
            return token;
        }
        let gate = self.keeper.login_lock(&self.store.id);
        let _gate = gate.lock().await;
        let kept = self.keeper.session(self.store, self.sessions);
        let alive = kept.filter(is_alive);
        if let Some(session) = &alive {
            if !is_ageing(session) {
                return Ok(session.token.clone());
            }
            if session.renewable && self.renew(session).await.is_ok() {
                let renewed = self.keeper.session(self.store, self.sessions);
                return Ok(renewed.map_or_else(|| session.token.clone(), |new| new.token));
            }
        }
        match self.sign_in_alone().await {
            Some(Ok(token)) => Ok(token),
            // Chưa hết hạn thì cứ dùng tiếp, dù không gia hạn hay đăng nhập lại được.
            Some(Err(trouble)) => match alive {
                Some(session) => Ok(session.token),
                None => Err(trouble),
            },
            None => alive
                .map(|session| session.token)
                .ok_or_else(Trouble::sign_in),
        }
    }

    /// Đăng nhập bằng những gì đã cất sẵn. `None` khi cách này cần người.
    async fn sign_in_alone(&self) -> Option<Result<String, Trouble>> {
        match &self.config.auth {
            VaultAuth::AppRole {
                mount: own,
                role_id,
            } => {
                let secret = self.store.credentials.get(SECRET_ID)?;
                let path = format!("auth/{}/login", mount(own, "approle"));
                let body = body_of(&[("role_id", role_id), ("secret_id", secret)]);
                Some(self.login(&path, &body, &[secret]).await)
            }
            VaultAuth::Password { .. } => {
                let password = self.store.credentials.get(PASSWORD)?;
                Some(self.with_password(password).await)
            }
            _ => None,
        }
    }

    async fn with_password(&self, password: &str) -> Result<String, Trouble> {
        let VaultAuth::Password {
            engine,
            mount: own,
            username,
        } = &self.config.auth
        else {
            return Err(Trouble::other("kết nối này không đăng nhập bằng mật khẩu"));
        };
        let name = username.trim();
        if name.is_empty() || name.contains('/') {
            return Err(Trouble::other("chưa điền tên đăng nhập"));
        }
        let path = format!("auth/{}/login/{name}", mount(own, engine.mount()));
        let body = json!({ "password": password });
        self.login(&path, &body, &[password]).await
    }

    pub(crate) async fn enter_password(&self, password: &str) -> Result<(), Trouble> {
        self.with_password(password).await.map(|_| ())
    }

    pub(super) async fn login(
        &self,
        path: &str,
        body: &Value,
        hidden: &[&str],
    ) -> Result<String, Trouble> {
        let answer = self
            .call("POST", path, &[], None, Some(body), hidden)
            .await?;
        self.signed(&answer)
    }

    /// Cất phiên từ câu trả lời của một lượt đăng nhập.
    pub(super) fn signed(&self, answer: &Response) -> Result<String, Trouble> {
        let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
        let auth = &body["auth"];
        if !auth["mfa_requirement"].is_null() {
            return Err(Trouble::other(
                "tài khoản này còn phải xác thực hai lớp ở bước đăng nhập, app chưa hỗ trợ. Lấy token \
                 ở nơi khác rồi đổi kết nối sang cách dán token",
            ));
        }
        let Some(token) = auth["client_token"]
            .as_str()
            .filter(|token| !token.is_empty())
        else {
            let why = said(answer)
                .map(|text| format!(": {text}"))
                .unwrap_or_default();
            return Err(Trouble::new(
                TroubleKind::Denied,
                format!("đăng nhập không được (mã {}){why}", answer.status),
            ));
        };
        let life = auth["lease_duration"]
            .as_i64()
            .filter(|seconds| *seconds > 0);
        let session = Session {
            token: token.to_owned(),
            refresh: None,
            expires_at: life.map(|seconds| now().saturating_add(seconds.saturating_mul(1000))),
            renewable: auth["renewable"].as_bool().unwrap_or(false),
            more: json!({ "ttl": life }),
        };
        self.keeper
            .keep_session(self.store, Some(session), self.sessions);
        Ok(token.to_owned())
    }

    async fn renew(&self, session: &Session) -> Result<(), Trouble> {
        let path = "auth/token/renew-self";
        let answer = self
            .call(
                "POST",
                path,
                &[],
                Some(&session.token),
                Some(&json!({})),
                &[],
            )
            .await?;
        self.signed(&answer).map(|_| ())
    }

    /// Lượt gọi mang token. Bị 403 thì hỏi một lần xem token còn sống không, để phân biệt hết hạn với
    /// thiếu quyền.
    pub(super) async fn authed(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Response, Trouble> {
        for again in [true, false] {
            let token = self.token().await?;
            let answer = self
                .call(method, path, query, Some(&token), None, &[])
                .await?;
            if answer.status != 403 {
                return Ok(answer);
            }
            let look = "auth/token/lookup-self";
            let looked = self.call("GET", look, &[], Some(&token), None, &[]).await?;
            if looked.status != 403 {
                return Ok(answer);
            }
            if self.static_token().is_some() || !again {
                break;
            }
            // Phiên đã hết hạn hay bị thu hồi: bỏ đi rồi thử đăng nhập lại.
            self.drop_session(&token).await;
        }
        if let VaultAuth::Token { from_file: true } = self.config.auth {
            return Err(Trouble::new(
                TroubleKind::Denied,
                "token trong ~/.vault-token đã hết hạn. Chạy \"vault login\" ở terminal rồi thử lại",
            ));
        }
        Err(Trouble::new(
            TroubleKind::SignIn,
            "token đã hết hạn hoặc không dùng được nữa",
        ))
    }
}

fn token_file(keeper: &Keeper) -> Option<String> {
    let text = fs::read_to_string(keeper.home.as_ref()?.join(".vault-token")).ok()?;
    Some(text.trim().to_owned()).filter(|token| !token.is_empty())
}

pub(crate) fn status(
    keeper: &Keeper,
    store: &Store,
    config: &HashiCorp,
    sessions: &dyn Sessions,
) -> Status {
    let ready = Status::Ready { until: None };
    let credential = |name| store.credentials.get(name).is_some();
    match config.auth {
        VaultAuth::Token { from_file: false } if credential(TOKEN) => return ready,
        VaultAuth::Token { from_file: true } if token_file(keeper).is_some() => return ready,
        VaultAuth::Token { .. } => return Status::NoCredentials,
        _ => {}
    }
    let session = keeper.session(store, sessions).filter(is_alive);
    if let Some(session) = session {
        return Status::Ready {
            until: session.expires_at,
        };
    }
    match config.auth {
        VaultAuth::AppRole { .. } if credential(SECRET_ID) => ready,
        VaultAuth::AppRole { .. } => Status::NoCredentials,
        VaultAuth::Password { .. } if credential(PASSWORD) => ready,
        _ => Status::SignedOut,
    }
}
