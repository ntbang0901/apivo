//! Gets AWS keys from local profiles, SSO profiles included.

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

/// The current SSO session of one portal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliSession {
    /// Unix milliseconds.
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

/// The profile name when this auth takes keys from `~/.aws`. An empty field means the default profile, as
/// in the AWS CLI, not leftover hand-typed keys beside it.
pub fn aws_profile_of(auth: &Auth) -> Option<String> {
    let name = auth.text("profile").filter(|_| auth.kind == KIND)?;
    let name = name.trim();
    Some(if name.is_empty() { "default" } else { name }.to_owned())
}

impl Desk {
    /// The profile this auth picks, or the run-wide one when the keys are empty.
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

    /// Reads a profile from `~/.aws`. No network.
    pub fn aws_login(&self, profile: &str) -> Result<AwsLogin, TokenError> {
        let source = self.aws.as_ref().ok_or_else(|| {
            TokenError::Keys("the ~/.aws directory cannot be read here".to_owned())
        })?;
        load_aws_profile(&source.directory, profile)
            .map_err(|error| TokenError::Keys(error.to_string()))
    }

    /// A session the AWS CLI signed in that is still valid.
    pub fn cli_session(&self, sso: &AwsSso) -> Option<CliSession> {
        let (access, until) = sso.cli_session(&self.aws.as_ref()?.directory)?;
        let expires_at = deadline(&Value::String(until), now())?;
        (expires_at > now() + MARGIN).then_some(CliSession { expires_at, access })
    }

    /// Requests a code for the user to confirm in the browser.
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

    /// Refreshes the current session. Concurrent callers share one refresh.
    pub async fn aws_renew(
        &self,
        info: TokenInfo,
        is_enough: impl Fn(&Token) -> bool + Send + 'static,
    ) -> Result<Token, TokenError> {
        let portal = info.portal.clone();
        let portal = portal.ok_or_else(|| TokenError::failed("this token is not from AWS"))?;
        // As in `obtain`: a cancel midway must still save the new session.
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
            .map_err(|_| TokenError::failed("the refresh was interrupted"))?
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

    /// A usable session: the app's, refreshed if needed, then the AWS CLI's.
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

    /// Temporary role keys, reused until near expiry.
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

    /// Fills the profile's keys into auth. With `quiet` no network is allowed, and missing keys give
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
        // A hand-typed token belongs to other keys.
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
        "not signed in to AWS for profile \"{}\", or the session has expired",
        sso.profile
    ))
}
