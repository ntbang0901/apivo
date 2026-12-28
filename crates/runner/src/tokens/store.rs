use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use s1post_oauth::{AwsKeys, AwsPortal, Config, Grant, Token};
use tokio::{sync::Mutex as Gate, time::timeout};

use super::TokenError;

/// Two login configurations waiting on each other must give up at some point.
const PATIENCE: Duration = Duration::from_secs(90);

/// Where tokens are kept between sends. Tokens are secrets, so it must encrypt or stay in memory.
pub trait TokenStore: Send + Sync {
    fn load(&self, key: &str) -> Result<Option<Token>, String>;
    fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), String>;
}

/// What a token is, so the user recognises it in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenInfo {
    /// Fingerprint of how it was obtained. Same key, same token.
    pub key: String,
    pub name: String,
    pub origin: TokenOrigin,
    /// Enough to refresh without any request. Holds client secrets and passwords in readable form, except
    /// values from the vault: only the item name is kept for those.
    pub config: Option<Box<Config>>,
    /// Like `config`, for an AWS sign-in session.
    pub portal: Option<AwsPortal>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenOrigin {
    OAuth {
        grant: Grant,
        host: String,
        scope: Option<String>,
    },
    /// ID of the login request.
    Request(String),
    /// An AWS IAM Identity Center session.
    AwsSso { host: String },
}

impl TokenInfo {
    pub fn of(config: &Config) -> Self {
        let url = config.token_url.as_ref().or(config.auth_url.as_ref());
        let host = url.and_then(|url| {
            let url = url::Url::parse(url).ok()?;
            Some(match url.port() {
                Some(port) => format!("{}:{port}", url.host_str()?),
                None => url.host_str()?.to_owned(),
            })
        });
        let host = host.unwrap_or_default();
        Self {
            key: config.fingerprint(),
            name: config.token_name.clone().unwrap_or_else(|| host.clone()),
            origin: TokenOrigin::OAuth {
                grant: config.grant,
                host,
                scope: config.scope.clone(),
            },
            config: Some(Box::new(config.clone())),
            portal: None,
        }
    }
}

/// The token store with the locks that make concurrent requests fetch a token only once.
pub struct Tokens {
    store: Box<dyn TokenStore>,
    gates: Mutex<HashMap<String, Arc<Gate<Latest>>>>,
    /// The chain holding the left key is waiting for the right one.
    waits: Mutex<Vec<(String, String)>>,
    /// Temporary AWS keys last a few hours, so they are stored nowhere.
    roles: Mutex<HashMap<String, Role>>,
}

/// The current temporary keys of a role, with the session they came from.
type Role = Arc<Gate<Option<(String, AwsKeys)>>>;

/// When the last fetch finished and how.
type Latest = Option<(Instant, Result<Token, TokenError>)>;

impl Tokens {
    pub fn new(store: impl TokenStore + 'static) -> Self {
        Self {
            store: Box::new(store),
            gates: Mutex::default(),
            waits: Mutex::default(),
            roles: Mutex::default(),
        }
    }

    pub fn load(&self, key: &str) -> Result<Option<Token>, TokenError> {
        self.store.load(key).map_err(TokenError::failed)
    }

    pub fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), TokenError> {
        self.store.save(info, token).map_err(TokenError::failed)
    }

    /// Gets the token for a key, one caller at a time. Those waiting take the result of the one ahead,
    /// even a failure so that 20 requests do not try a wrong password 20 times, and even a token about to expire.
    ///
    /// `held` are the keys this calling chain already holds.
    pub(crate) async fn once<F>(
        &self,
        info: &TokenInfo,
        held: &[String],
        is_enough: impl Fn(&Token) -> bool,
        make: impl FnOnce(Option<Token>) -> F,
    ) -> Result<Token, TokenError>
    where
        F: Future<Output = Result<Token, TokenError>>,
    {
        let asked = Instant::now();
        let gate = self.gate(&info.key);
        let Some(queued) = self.queue(&info.key, held) else {
            // Waiting here would be two sides waiting for each other. Going on lets the chain meet the request
            // that waits for it and report it as it does with one thread.
            let token = make(self.load(&info.key)?).await?;
            self.save(info, &token)?;
            return Ok(token);
        };
        let latest = timeout(PATIENCE, gate.lock()).await;
        drop(queued);
        let mut latest =
            latest.map_err(|_| TokenError::failed("waited too long for another token request"))?;
        let saved = self.load(&info.key)?;
        if let Some(token) = saved.as_ref().filter(|token| is_enough(token)) {
            return Ok(token.clone());
        }
        if let Some((at, result)) = &*latest
            && *at > asked
        {
            return result.clone();
        }
        let result = match make(saved).await {
            Ok(token) => self.save(info, &token).map(|()| token),
            Err(error) => Err(error),
        };
        *latest = Some((Instant::now(), result.clone()));
        result
    }

    /// Records that the chain holding `held` is about to wait for `wanted`. `None` when the holder of
    /// `wanted`, followed through what it waits for, needs a key in `held`.
    fn queue(&self, wanted: &str, held: &[String]) -> Option<Queued<'_>> {
        let mut waits = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = vec![wanted];
        let mut seen = HashSet::new();
        while let Some(key) = next.pop() {
            if held.iter().any(|one| one == key) {
                return None;
            }
            if seen.insert(key) {
                let further = waits.iter().filter(|(holder, _)| holder == key);
                next.extend(further.map(|(_, wanted)| wanted.as_str()));
            }
        }
        let added: Vec<_> = held
            .iter()
            .map(|one| (one.clone(), wanted.to_owned()))
            .collect();
        waits.extend(added.iter().cloned());
        Some(Queued {
            waits: &self.waits,
            added,
        })
    }

    pub(super) fn role(&self, key: &str) -> Role {
        let mut roles = self.roles.lock().unwrap_or_else(PoisonError::into_inner);
        roles.entry(key.to_owned()).or_default().clone()
    }

    fn gate(&self, key: &str) -> Arc<Gate<Latest>> {
        let mut gates = self.gates.lock().unwrap_or_else(PoisonError::into_inner);
        gates.entry(key.to_owned()).or_default().clone()
    }
}

/// One caller waiting for a key, removed when the wait ends or is abandoned.
struct Queued<'a> {
    waits: &'a Mutex<Vec<(String, String)>>,
    added: Vec<(String, String)>,
}

impl Drop for Queued<'_> {
    fn drop(&mut self) {
        let mut waits = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        for one in &self.added {
            if let Some(at) = waits.iter().position(|other| other == one) {
                waits.swap_remove(at);
            }
        }
    }
}

/// Remembered only until the program exits.
#[derive(Default)]
pub struct MemoryTokens(Mutex<HashMap<String, Token>>);

impl TokenStore for MemoryTokens {
    fn load(&self, key: &str) -> Result<Option<Token>, String> {
        let saved = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(saved.get(key).cloned())
    }

    fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), String> {
        let mut saved = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        saved.insert(info.key.clone(), token.clone());
        Ok(())
    }
}
