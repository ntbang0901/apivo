//! Lấy khóa AWS từ profile trên máy, kể cả profile phải đăng nhập SSO.

use std::sync::Arc;

use s1post_auth::{AwsLogin, AwsProfile, AwsSso, load_aws_profile};
use s1post_core::Auth;
use s1post_oauth::{AwsKeys, AwsPortal, DeviceCode, OAuthError, Poll, Registration, Token};
use serde_json::{Value, json};

use super::{
    Desk, TokenError, TokenInfo, TokenOrigin,
    desk::MARGIN,
    moment::{deadline, now},
};
use crate::event::{Event, Reveal};

pub const KIND: &str = "awsv4";

/// Phiên SSO đang có của một cổng.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliSession {
    /// Mili giây từ 1970.
    pub expires_at: i64,
    access: String,
}

impl TokenInfo {
    pub fn of_aws(sso: &AwsSso) -> Self {
        let own = Self::of_portal(portal(sso));
        Self {
            name: sso.session.clone().unwrap_or_else(|| own.name.clone()),
            ..own
        }
    }

    pub fn of_portal(portal: AwsPortal) -> Self {
        let host = portal.host().to_owned();
        Self {
            key: portal.fingerprint(),
            name: host.clone(),
            origin: TokenOrigin::AwsSso { host },
            config: None,
            portal: Some(portal),
        }
    }
}

fn portal(sso: &AwsSso) -> AwsPortal {
    AwsPortal {
        start_url: sso.start_url.clone(),
        region: sso.sso_region.clone(),
        endpoint: sso.endpoint.clone(),
    }
}

/// Tên profile khi xác thực này lấy khóa từ `~/.aws`. Ô để trống nghĩa là profile mặc định, như ở
/// AWS CLI, chứ không phải khóa gõ tay còn sót lại bên cạnh.
pub fn aws_profile_of(auth: &Auth) -> Option<String> {
    let name = auth.text("profile").filter(|_| auth.kind == KIND)?;
    let name = name.trim();
    Some(if name.is_empty() { "default" } else { name }.to_owned())
}

impl Desk {
    /// Profile mà xác thực này chọn, hoặc profile chọn cho cả lần chạy khi khóa để trống.
    pub fn aws_profile(&self, auth: &Auth) -> Option<String> {
        if auth.kind != KIND {
            return None;
        }
        let own = aws_profile_of(auth);
        let is_typed = || {
            let key = auth.text("accessKey");
            key.is_some_and(|key| !key.trim().is_empty())
        };
        let for_all = self.aws.as_ref().and_then(|source| source.profile.clone());
        for_all.filter(|_| own.is_some() || !is_typed()).or(own)
    }

    /// Đọc profile trong `~/.aws`. Không gọi mạng.
    pub fn aws_login(&self, profile: &str) -> Result<AwsLogin, TokenError> {
        let source = self.aws.as_ref().ok_or_else(|| {
            TokenError::Keys("nơi đang chạy không đọc được thư mục ~/.aws".to_owned())
        })?;
        load_aws_profile(&source.directory, profile)
            .map_err(|error| TokenError::Keys(error.to_string()))
    }

    /// Phiên AWS CLI đã đăng nhập và còn hạn.
    pub fn cli_session(&self, sso: &AwsSso) -> Option<CliSession> {
        let (access, until) = sso.cli_session(&self.aws.as_ref()?.directory)?;
        let expires_at = deadline(&Value::String(until), now())?;
        (expires_at > now() + MARGIN).then_some(CliSession { expires_at, access })
    }

    /// Xin mã để người dùng xác nhận trên trình duyệt.
    pub async fn aws_device(
        &self,
        portal: &AwsPortal,
    ) -> Result<(Registration, DeviceCode), TokenError> {
        let ask = portal.register_request().map_err(TokenError::failed)?;
        let answer = self.send(ask, &[]).await?;
        let client = Registration::read(answer.response()).map_err(TokenError::failed)?;
        let ask = portal.device_request(&client).map_err(TokenError::failed)?;
        let answer = self.send(ask, &[&client.secret]).await?;
        let code = DeviceCode::read_aws(answer.response(), now()).map_err(TokenError::failed)?;
        Ok((client, code))
    }

    pub async fn aws_poll(
        &self,
        portal: &AwsPortal,
        client: &Registration,
        code: &DeviceCode,
        interval: u64,
    ) -> Result<Result<Poll, OAuthError>, TokenError> {
        let ask = portal.poll_request(client, code);
        let ask = ask.map_err(TokenError::failed)?;
        let answer = self.send(ask, &[&client.secret, &code.device_code]).await?;
        Ok(DeviceCode::poll_aws(
            answer.response(),
            client,
            interval,
            now(),
        ))
    }

    /// Làm mới phiên đang dùng. Ai cần cùng lúc thì chờ chung một lần làm mới.
    pub async fn aws_renew(
        &self,
        info: TokenInfo,
        is_enough: impl Fn(&Token) -> bool + Send + 'static,
    ) -> Result<Token, TokenError> {
        let portal = info.portal.clone();
        let portal = portal.ok_or_else(|| TokenError::failed("token này không phải của AWS"))?;
        // Như ở `obtain`: hủy giữa chừng thì phiên mới vẫn phải được cất.
        let desk = self.clone();
        let renewing = tokio::spawn(async move {
            let tokens = desk.tokens.clone();
            let renew = |saved: Option<Token>| async {
                desk.aws_refresh(&portal, &saved.unwrap_or_default()).await
            };
            tokens.once(&info, &[], is_enough, renew).await
        });
        renewing
            .await
            .map_err(|_| TokenError::failed("việc làm mới bị ngắt"))?
    }

    pub async fn aws_refresh(
        &self,
        portal: &AwsPortal,
        token: &Token,
    ) -> Result<Token, TokenError> {
        let ask = portal.refresh_request(token).map_err(TokenError::failed)?;
        let secret = |text: Option<&String>| text.cloned().unwrap_or_default();
        let secrets = [
            secret(token.refresh.as_ref()),
            secret(token.registration.as_ref().map(|client| &client.secret)),
        ];
        let answer = self.send(ask, &[&secrets[0], &secrets[1]]).await?;
        let renewed = Token::read_aws(answer.response(), now()).map_err(TokenError::failed)?;
        Ok(token.renewed(renewed))
    }

    /// Phiên còn dùng được: của app, làm mới nếu cần, rồi tới của AWS CLI.
    async fn aws_session(&self, sso: &AwsSso) -> Result<String, TokenError> {
        let info = TokenInfo::of_aws(sso);
        let is_enough = |token: &Token| token.is_fresh(false, now() + MARGIN);
        let saved = self.tokens.load(&info.key)?;
        if let Some(token) = saved.as_ref().filter(|token| is_enough(token)) {
            return Ok(token.access.clone());
        }
        let can_refresh = saved.is_some_and(|token| {
            let client = token.registration.as_ref();
            token.refresh.is_some() && client.is_some_and(|client| client.is_alive(now()))
        });
        if can_refresh && let Ok(token) = self.aws_renew(info, is_enough).await {
            return Ok(token.access);
        }
        match self.cli_session(sso) {
            Some(session) => Ok(session.access),
            None => Err(no_session(sso)),
        }
    }

    /// Khóa tạm của role, dùng lại cho tới khi gần hết hạn.
    async fn aws_keys(&self, sso: &AwsSso) -> Result<AwsKeys, TokenError> {
        let session = self.aws_session(sso).await?;
        let place = self.tokens.role(&role_key(sso));
        let mut kept = place.lock().await;
        if let Some((issuer, keys)) = &*kept
            && *issuer == session
            && keys.expires_at > now() + MARGIN
        {
            return Ok(keys.clone());
        }
        let ask = portal(sso)
            .keys_request(&sso.account, &sso.role, &session)
            .map_err(|error| TokenError::Keys(error.to_string()))?;
        let answer = self.send(ask, &[&session]).await?;
        let keys = AwsKeys::read(answer.response()).map_err(|error| match error {
            OAuthError::NeedsLogin => no_session(sso),
            error => TokenError::Keys(error.to_string()),
        })?;
        *kept = Some((session, keys.clone()));
        Ok(keys)
    }

    /// Điền khóa của profile vào xác thực. `quiet` là không được gọi mạng, khi đó khóa chưa có thì trả
    /// `None`.
    pub(super) async fn with_aws(
        &self,
        auth: Auth,
        profile: &str,
        quiet: bool,
    ) -> Result<Option<Auth>, TokenError> {
        let keys = match self.aws_login(profile)? {
            AwsLogin::Keys(keys) => keys,
            AwsLogin::Sso(sso) => {
                let keys = if quiet {
                    let place = self.tokens.role(&role_key(&sso));
                    let kept = place.lock().await;
                    let fresh = kept.as_ref().filter(|(_, keys)| keys.expires_at > now());
                    let Some((_, keys)) = fresh else {
                        return Ok(None);
                    };
                    keys.clone()
                } else {
                    self.aws_keys(&sso).await?
                };
                AwsProfile {
                    access_key: keys.access_key,
                    secret_key: keys.secret_key,
                    session_token: Some(keys.session_token),
                    region: sso.region,
                }
            }
        };
        let has_region = auth.text("region").is_some_and(|text| !text.is_empty());
        let mut auth = auth
            .with("accessKey", keys.access_key)
            .with("secretKey", keys.secret_key);
        // Token gõ tay thuộc về khóa khác.
        auth.params.remove("sessionToken");
        if let Some(token) = keys.session_token {
            auth = auth.with("sessionToken", token);
        }
        if let Some(region) = keys.region.filter(|_| !has_region) {
            auth = auth.with("region", region);
        }
        self.listener.reveal(Reveal::Login(&auth));
        Ok(Some(auth))
    }

    pub(super) fn warn(&self, text: String) {
        self.listener.on(&Event::Warning {
            item: Some(Arc::clone(&self.item)),
            text,
        });
    }
}

fn role_key(sso: &AwsSso) -> String {
    json!([portal(sso).fingerprint(), sso.account, sso.role]).to_string()
}

fn no_session(sso: &AwsSso) -> TokenError {
    TokenError::LoginNeeded(format!(
        "chưa đăng nhập AWS cho profile \"{}\", hoặc phiên đã hết hạn",
        sso.profile
    ))
}
