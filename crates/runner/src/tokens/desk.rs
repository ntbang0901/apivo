use std::sync::Arc;

use apivo_core::{Auth, Body, Exchange, Headers, Request};
use apivo_http::{Client, ConnectionUse, Guard, ProxyOverride, SendOptions};
use apivo_model::{Encoding, UrlDef};
use apivo_oauth::{Config, Grant, OAuthError, Token};

use super::{TokenError, TokenInfo, Tokens, moment::now};
use crate::{
    event::{Delivery, Event, Listener, Reveal, Source},
    options::AwsSource,
    plan::ItemInfo,
    seal::Guards,
    session::Tools,
    vault::{Carried, HostGuard, LoginSecrets, Released, VaultSecret},
};

/// Refresh a token with less than this left before sending, so it does not expire on the way. Milliseconds.
pub(super) const MARGIN: i64 = 30_000;

/// Talks to the provider: sends the token steps with the engine's own client and reports each exchange
/// like any other send.
#[derive(Clone)]
pub struct Desk {
    client: Client,
    user_agent: String,
    options: SendOptions,
    pub(super) listener: Arc<dyn Listener>,
    pub(super) item: Arc<ItemInfo>,
    pub(super) tokens: Arc<Tokens>,
    pub(super) aws: Option<AwsSource>,
    /// Values taken from the vault, to find them in every exchange and in what is about to be stored.
    released: Arc<Released>,
    /// Vault items inside the token settings, which every exchange carries. The provider must be in their
    /// allowed hosts.
    held: Vec<VaultSecret>,
}

/// What kind of token is needed.
#[derive(Clone, Debug)]
pub enum Want {
    /// Any usable token.
    Usable,
    /// One other than this value, which the server rejected.
    OtherThan(String),
}

impl Desk {
    pub(crate) fn new(
        tools: &Tools,
        options: SendOptions,
        listener: Arc<dyn Listener>,
        item: Arc<ItemInfo>,
        released: Arc<Released>,
        held: Vec<VaultSecret>,
    ) -> Self {
        Self {
            client: tools.client.clone(),
            user_agent: tools.config.user_agent.clone(),
            options,
            listener,
            item,
            tokens: tools.config.tokens.clone(),
            aws: tools.config.aws.clone(),
            released,
            held,
        }
    }

    /// Takes the same route the request needing the token chose.
    #[must_use]
    pub fn via(mut self, proxy: Option<ProxyOverride>) -> Self {
        self.options.proxy = proxy;
        self
    }

    /// Reports what in the token settings came from the vault.
    #[must_use]
    pub fn holding(mut self, secrets: &LoginSecrets) -> Self {
        for secret in &secrets.items {
            self.hold(secret);
        }
        for value in &secrets.computed {
            self.listener.reveal(Reveal::Secret(value));
            self.released.hide(value);
        }
        self
    }

    pub(crate) fn hold(&mut self, secret: &VaultSecret) {
        self.listener.reveal(Reveal::Secret(&secret.value));
        self.released.add(secret);
        self.held.push(secret.clone());
    }

    /// Describes the token about to be stored. The token store is outside the vault, so it holds item names, not values.
    pub fn info(&self, config: &Config) -> TokenInfo {
        self.released.strip(TokenInfo::of(config))
    }

    fn guard(&self, held: &[VaultSecret]) -> HostGuard {
        HostGuard {
            released: self.released.clone(),
            carried: held.iter().cloned().map(Carried::anywhere).collect(),
            signed: vec![],
        }
    }

    /// The browser is about to open `page`, so that host receives everything in the address. Only part of
    /// the token settings is there, so each value is searched for.
    pub fn check_page(&self, page: &str) -> Result<(), TokenError> {
        let mut request = Request {
            method: "GET".into(),
            url: UrlDef::parse(page)
                .to_wire(Encoding::Standard)
                .map_err(TokenError::failed)?,
            headers: Headers::new(),
            body: Body::empty(),
        };
        let checked = self.guard(&[]).check(&mut request, false);
        checked.map(|_| ()).map_err(|barred| {
            TokenError::failed(format!(
                "\"{}\" from the vault may not be sent to {}, so the sign-in page was not opened",
                barred.secret, barred.host
            ))
        })
    }

    /// The same token source, reporting each exchange to another listener.
    #[must_use]
    pub fn heard_by(&self, listener: Arc<dyn Listener>) -> Self {
        Self {
            listener,
            ..self.clone()
        }
    }

    /// Sends one step. `secrets` are values in the request that their field names do not reveal as secret.
    pub async fn send(
        &self,
        mut request: Request,
        secrets: &[&str],
    ) -> Result<Arc<Exchange>, TokenError> {
        for secret in secrets {
            let shown = Auth::new("bearer").with("token", *secret);
            self.listener.reveal(Reveal::Login(&shown));
        }
        if !request.headers.contains("User-Agent") {
            request.headers.push("User-Agent", self.user_agent.as_str());
        }
        let options = SendOptions {
            // Website cookies must not mix into getting a token.
            use_cookies: false,
            hidden_headers: vec![],
            chunked: false,
            connection: ConnectionUse::Shared,
            guard: Some(match &self.options.guard {
                Some(kept) => {
                    Arc::new(Guards(vec![Arc::new(self.guard(&self.held)), kept.clone()]))
                }
                None => Arc::new(self.guard(&self.held)),
            }),
            ..self.options.clone()
        };
        let result: Delivery = match self.client.send(request, &options).await {
            Ok(exchange) => Ok(Arc::new(exchange)),
            Err(error) => Err(Arc::from(error)),
        };
        self.listener.on(&Event::Traffic {
            item: self.item.clone(),
            source: Source::Token,
            result: result.clone(),
        });
        result.map_err(|error| TokenError::failed(&error.error))
    }

    /// Exchanges the code from the sign-in page for a token.
    pub async fn redeem(
        &self,
        config: &Config,
        code: &str,
        redirect_uri: &str,
        verifier: Option<&str>,
    ) -> Result<Token, TokenError> {
        let request = config
            .code_request(code, redirect_uri, verifier)
            .map_err(TokenError::failed)?;
        let secrets: Vec<&str> = [code].into_iter().chain(verifier).collect();
        self.token(request, &secrets).await
    }

    /// A token to send now: stored, refreshed or newly fetched. Types that need a person and have no other
    /// way return [`TokenError::LoginNeeded`].
    pub async fn obtain(&self, config: &Config, want: Want) -> Result<Token, TokenError> {
        let info = self.info(config);
        if let Some(token) = self.tokens.load(&info.key)?
            && is_enough(config, &want, &token)
        {
            return Ok(token);
        }
        // Runs detached: if the user cancels during a refresh the new refresh token must still be saved,
        // because the old one is already invalid.
        let (desk, config) = (self.clone(), config.clone());
        tokio::spawn(async move {
            let tokens = desk.tokens.clone();
            let enough = |token: &Token| is_enough(&config, &want, token);
            tokens
                .once(&info, &[], enough, |saved| {
                    desk.renew(&config, &want, saved)
                })
                .await
        })
        .await
        .map_err(|_| TokenError::failed("getting the token was interrupted"))?
    }

    /// Fetches a new token even when the current one still works.
    pub async fn fetch(&self, config: &Config) -> Result<Token, TokenError> {
        let request = config.direct_request().map_err(|error| match error {
            OAuthError::NeedsLogin => login_needed(config),
            error => TokenError::failed(error),
        })?;
        self.token(request, &[]).await
    }

    pub async fn refresh(&self, config: &Config, token: &Token) -> Result<Token, TokenError> {
        let request = config.refresh_request(token).map_err(TokenError::failed)?;
        let secret = token.refresh.as_deref().unwrap_or_default();
        Ok(token.renewed(self.token(request, &[secret]).await?))
    }

    async fn renew(
        &self,
        config: &Config,
        want: &Want,
        saved: Option<Token>,
    ) -> Result<Token, TokenError> {
        let Some(old) = saved.filter(|token| token.refresh.is_some()) else {
            return self.fetch(config).await;
        };
        let error = match self.refresh(config, &old).await {
            Ok(token) => return Ok(token),
            Err(error) => error,
        };
        if matches!(want, Want::Usable) && old.is_fresh(config.uses_id_token, now()) {
            let text = format!(
                "could not refresh the token, so the expiring one is still used: {}",
                error.reason()
            );
            self.warn(text);
            return Ok(old);
        }
        if config.grant.needs_person() {
            let what = match want {
                Want::Usable => "the token has expired and cannot be refreshed",
                Want::OtherThan(_) => "could not refresh the token",
            };
            return Err(TokenError::LoginNeeded(format!(
                "{what} ({})",
                error.reason()
            )));
        }
        self.fetch(config).await
    }

    async fn token(&self, request: Request, secrets: &[&str]) -> Result<Token, TokenError> {
        let exchange = self.send(request, secrets).await?;
        Token::read(exchange.response(), now()).map_err(TokenError::failed)
    }
}

pub(super) fn is_enough(config: &Config, want: &Want, token: &Token) -> bool {
    let uses_id = config.uses_id_token;
    match want {
        Want::OtherThan(refused) => token.value(uses_id).is_some_and(|value| value != refused),
        Want::Usable if !config.auto_refresh => true,
        Want::Usable => {
            // When it cannot be refreshed, use it until it really expires.
            let is_last = config.grant.needs_person() && token.refresh.is_none();
            let margin = if is_last { 0 } else { MARGIN };
            token.is_fresh(uses_id, now() + margin)
        }
    }
}

pub(super) fn login_needed(config: &Config) -> TokenError {
    let name = match config.grant {
        Grant::AuthorizationCode => "Authorization Code",
        Grant::AuthorizationCodePkce => "Authorization Code + PKCE",
        Grant::Implicit => "Implicit",
        Grant::DeviceCode => "Device Code",
        Grant::Password | Grant::ClientCredentials => "OAuth 2.0",
    };
    TokenError::LoginNeeded(format!(
        "{name} auth needs you to sign in with the browser before sending"
    ))
}
