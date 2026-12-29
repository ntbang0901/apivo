//! Puts tokens into auth before signing.

use std::{pin::Pin, sync::Arc};

use apivo_core::{Auth, Scopes};
use apivo_http::SendOptions;
use apivo_oauth::{Config, KIND as OAUTH2, Token};

use super::{
    Desk, TokenError, TokenInfo, Want,
    aws::KIND as AWS_V4,
    desk::{is_enough, login_needed},
    login_request::{KIND as LOGIN_REQUEST, LoginRequest},
    moment::now,
    params::usable_paste,
};
use crate::{
    event::{ItemOutcome, Source},
    item::{Finished, Turn},
    plan::{ItemInfo, Step},
    saved::Errand,
    session::Session,
    vault::LoginSecrets,
};

/// Auth with every value needed to sign.
pub(crate) struct Authorized {
    /// `None` when the request needs no auth.
    pub auth: Option<Auth>,
    /// Set when the token can be fetched again, for use if the server answers 401.
    pub lease: Option<Lease>,
}

/// The token just attached and how to get another.
pub(crate) struct Lease {
    pub auth: Auth,
    sent: String,
    /// A pasted token. The token settings next to it were not checked, so values may still be missing.
    pub pasted: bool,
}

/// The request that needs a token.
pub(crate) struct Caller<'a> {
    pub item: &'a Arc<ItemInfo>,
    pub turn: &'a Turn,
    pub options: &'a SendOptions,
    /// Auth inherited from a parent rather than the request's own.
    pub inherits: bool,
    pub secrets: &'a LoginSecrets,
}

impl Session {
    fn desk(&self, caller: &Caller<'_>) -> Desk {
        Desk::new(
            &self.tools,
            SendOptions {
                // Token requests carry secrets too, so the run's doorkeeper sees them.
                guard: self
                    .seal
                    .as_ref()
                    .and_then(|seal| seal.guard(Source::Token)),
                ..caller.options.clone()
            },
            self.listener.clone(),
            caller.item.clone(),
            self.released.clone(),
            caller.secrets.items.clone(),
        )
    }

    /// Types without tokens are returned unchanged.
    pub async fn authorize(
        self: &Arc<Self>,
        auth: Option<Auth>,
        caller: Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Authorized, TokenError> {
        let plain = |auth| Ok(Authorized { auth, lease: None });
        let Some(auth) = auth else { return plain(None) };
        match auth.kind.as_str() {
            OAUTH2 => {
                let config = Config::read(&auth).map_err(TokenError::failed)?;
                let Some(config) = config else {
                    return plain(Some(auth));
                };
                match usable_paste(&auth) {
                    // Pasted tokens often travel with imported collections and have long expired.
                    Some(sent) => Ok(Authorized {
                        lease: (config.auto_refresh && config.retry_on_401).then(|| Lease {
                            auth: auth.clone(),
                            sent,
                            pasted: true,
                        }),
                        auth: Some(auth),
                    }),
                    None => {
                        self.with_oauth_boxed(auth, &config, Want::Usable, &caller)
                            .await
                    }
                }
            }
            LOGIN_REQUEST => {
                let login = LoginRequest::read(&auth).map_err(TokenError::failed)?;
                if login.request == caller.item.id {
                    // A collection sets shared auth from a login request inside itself: that request is sent
                    // without the token.
                    return if caller.inherits {
                        plain(None)
                    } else {
                        Err(TokenError::failed(
                            "a login request cannot get its token from itself. Change its auth",
                        ))
                    };
                }
                self.with_login(auth, &login, Want::Usable, &caller, scopes)
                    .await
            }
            AWS_V4 => {
                let desk = self.desk(&caller);
                let Some(profile) = desk.aws_profile(&auth) else {
                    return plain(Some(auth));
                };
                plain(self.with_aws_boxed(&desk, auth, &profile, &caller).await?)
            }
            _ => plain(Some(auth)),
        }
    }

    async fn with_aws(
        &self,
        desk: &Desk,
        auth: Auth,
        profile: &str,
        caller: &Caller<'_>,
    ) -> Result<Option<Auth>, TokenError> {
        let filled = desk.with_aws(auth, profile, self.preview).await;
        if !self.preview {
            return filled.map_err(|error| match (error, self.tools.config.login_hint) {
                (TokenError::LoginNeeded(why), Some(_)) => TokenError::LoginNeeded(format!(
                    "{why}. Run `aws sso login --profile {profile}`, then try again"
                )),
                (error, _) => error,
            });
        }
        // A preview shows the unsigned request, with the reason.
        Ok(filled.unwrap_or_else(|error| {
            self.warn(caller.item, error.to_string());
            None
        }))
    }

    /// Gets another token after the server rejected the one sent.
    pub async fn renew(
        self: &Arc<Self>,
        lease: Lease,
        caller: Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Authorized, TokenError> {
        let Lease { auth, sent, .. } = lease;
        let want = Want::OtherThan(sent);
        if auth.kind == LOGIN_REQUEST {
            let login = LoginRequest::read(&auth).map_err(TokenError::failed)?;
            return self.with_login(auth, &login, want, &caller, scopes).await;
        }
        let config = Config::read(&auth).map_err(TokenError::failed)?;
        let config = config
            .ok_or_else(|| TokenError::failed("there are no settings for getting a token"))?;
        self.with_oauth_boxed(auth, &config, want, &caller).await
    }

    async fn with_oauth(
        &self,
        auth: Auth,
        config: &Config,
        want: Want,
        caller: &Caller<'_>,
    ) -> Result<Authorized, TokenError> {
        if self.preview {
            let saved = self.tools.config.tokens.load(&TokenInfo::of(config).key)?;
            let saved = saved.filter(|token| is_enough(config, &want, token));
            if saved.is_none() {
                self.warn(
                    caller.item,
                    if config.grant.needs_person() {
                        login_needed(config).to_string()
                    } else {
                        "no token yet; the app will get one when sending".to_owned()
                    },
                );
            }
            let value = saved
                .as_ref()
                .and_then(|token| token.value(config.uses_id_token));
            return Ok(Authorized {
                auth: value.map(|value| auth.with("accessToken", value)),
                lease: None,
            });
        }
        self.listener.reveal(crate::event::Reveal::Login(&auth));
        // Logging in through the browser is waiting for the user.
        let _hold = config.grant.needs_person().then(|| self.scripts.hold());
        let token = self
            .desk(caller)
            .obtain(config, want)
            .await
            .map_err(|error| self.with_hint(error))?;
        let value = token.value(config.uses_id_token).ok_or_else(|| {
            TokenError::failed(if config.uses_id_token {
                "the provider returned no ID token. Add openid to the scope and get a new token, or send the access token instead"
            } else {
                "the provider returned only an ID token, no access token. Send the ID token instead"
            })
        })?;
        let can_renew = config.auto_refresh && config.retry_on_401;
        let can_renew = can_renew && (token.refresh.is_some() || !config.grant.needs_person());
        let lease = can_renew.then(|| Lease {
            auth: auth.clone(),
            sent: value.to_owned(),
            pasted: false,
        });
        let mut filled = auth.with("accessToken", value);
        if let Some(kind) = &token.kind {
            filled = filled.with("tokenType", kind.as_str());
        }
        Ok(Authorized {
            auth: Some(filled),
            lease,
        })
    }

    fn with_hint(&self, error: TokenError) -> TokenError {
        match (error, self.tools.config.login_hint) {
            (TokenError::LoginNeeded(why), Some(hint)) => {
                TokenError::LoginNeeded(format!("{why}. {hint}"))
            }
            (error, _) => error,
        }
    }

    async fn with_login(
        self: &Arc<Self>,
        auth: Auth,
        login: &LoginRequest,
        want: Want,
        caller: &Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Authorized, TokenError> {
        let step = self.steps.iter().find(|step| step.info.id == login.request);
        let name = step.map_or("the login request", |step| &*step.info.name);
        let info = login.info(name, &scopes.environment);
        let is_enough = |token: &Token| match &want {
            Want::OtherThan(refused) => token.access != *refused,
            Want::Usable => token.is_fresh(false, now()),
        };
        let tokens = &self.tools.config.tokens;
        if self.preview {
            let saved = tokens.load(&info.key)?.filter(is_enough);
            if saved.is_none() {
                self.warn(
                    caller.item,
                    "no token yet; the app will run the login request when sending".to_owned(),
                );
            }
            return Ok(Authorized {
                auth: saved.map(|token| login.apply(&token.access)),
                lease: None,
            });
        }
        let is_waiting = caller.turn.errand.waiting.contains(&login.request);
        if is_waiting || self.logs_in_circles(&login.request) {
            return Err(TokenError::failed(format!(
                "\"{name}\" needs itself to sign in, so it would never finish. Change its auth"
            )));
        }
        let ready = tokens.load(&info.key)?.filter(is_enough);
        let token = match ready {
            Some(token) => token,
            None => {
                let mut errand = caller.turn.errand.clone();
                errand.logins.push(info.key.clone());
                tokens
                    .once(&info, &caller.turn.errand.logins, is_enough, |_| {
                        self.log_in(step, login, name, errand, caller, scopes)
                    })
                    .await?
            }
        };
        let lease = (!auth.flag("disableRetryRequest")).then(|| Lease {
            auth,
            sent: token.access.clone(),
            pasted: false,
        });
        Ok(Authorized {
            auth: Some(login.apply(&token.access)),
            lease,
        })
    }

    /// Whether following login requests from `first` comes back around. Must be known before holding any
    /// token lock, or two threads entering the loop from both ends wait forever.
    fn logs_in_circles(&self, first: &str) -> bool {
        let mut seen = vec![first.to_owned()];
        loop {
            let step = self
                .steps
                .iter()
                .find(|step| seen.last() == Some(&step.info.id));
            let Some(step) = step else { return false };
            let own = step.request.auth.as_ref();
            let auth = own.or(step.inherited_auth.as_ref());
            let auth = auth.filter(|auth| auth.kind == LOGIN_REQUEST);
            let Some(Ok(next)) = auth.map(LoginRequest::read) else {
                return false;
            };
            // Shared auth pointing at itself is sent without a token.
            if own.is_none() && next.request == step.info.id {
                return false;
            }
            if seen.contains(&next.request) {
                return true;
            }
            seen.push(next.request);
        }
    }

    async fn log_in(
        self: &Arc<Self>,
        step: Option<&Step>,
        login: &LoginRequest,
        name: &str,
        errand: Errand,
        caller: &Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Token, TokenError> {
        let who = step.map_or("the login request".to_owned(), |_| {
            format!("login request \"{name}\"")
        });
        let because = |reason: String| TokenError::failed(format!("cannot use {who}: {reason}"));
        caller.turn.errand.may_grow().map_err(because)?;
        let outcome = match step {
            Some(step) => {
                let mut turn = caller.turn.inside(&step.info);
                turn.errand = Errand {
                    for_token: true,
                    ..errand.with(&step.info.id)
                };
                let finished = self.perform_boxed(step, turn, scopes.clone()).await;
                // Login scripts often store more variables, so keep them as when sent by hand.
                let local = std::mem::take(&mut scopes.local);
                *scopes = Scopes {
                    local,
                    ..finished.scopes
                };
                finished.report.outcome
            }
            None => {
                let saved = self.saved_requests.as_ref();
                let saved = saved.ok_or_else(|| {
                    because("that request is not in the running collection".into())
                })?;
                let errand = Errand {
                    for_token: true,
                    clock: Some(self.scripts.clock()),
                    ..errand
                };
                let sent = saved.send(&login.request, errand).await;
                sent.map_err(because)?.outcome.clone()
            }
        };
        match outcome {
            ItemOutcome::Answered(exchange) => login.extract(&exchange).map_err(because),
            ItemOutcome::Failed(error) => Err(because(error.error.to_string())),
            ItemOutcome::NotSent(reason) => Err(because(reason)),
            ItemOutcome::Skipped | ItemOutcome::Preview { .. } => {
                Err(because("its script skipped the send".into()))
            }
            ItemOutcome::Called(_) => Err(because("it is not an HTTP request".into())),
        }
    }

    /// Boxed in its own function: inside `authorize` every level of a login chain would reserve stack for
    /// this token step, though it only runs at the last level.
    fn with_oauth_boxed<'a>(
        &'a self,
        auth: Auth,
        config: &'a Config,
        want: Want,
        caller: &'a Caller<'_>,
    ) -> Pin<Box<dyn Future<Output = Result<Authorized, TokenError>> + Send + 'a>> {
        Box::pin(self.with_oauth(auth, config, want, caller))
    }

    /// Like [`Self::with_oauth_boxed`].
    fn with_aws_boxed<'a>(
        &'a self,
        desk: &'a Desk,
        auth: Auth,
        profile: &'a str,
        caller: &'a Caller<'_>,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Auth>, TokenError>> + Send + 'a>> {
        Box::pin(self.with_aws(desk, auth, profile, caller))
    }

    /// Runs a request inside another. The return type is spelled out so the compiler can break the recursion.
    fn perform_boxed<'a>(
        self: &'a Arc<Self>,
        step: &'a Step,
        turn: Turn,
        scopes: Scopes,
    ) -> Pin<Box<dyn Future<Output = Finished> + Send + 'a>> {
        Box::pin(self.perform(step, turn, scopes))
    }
}
