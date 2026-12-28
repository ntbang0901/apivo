//! Sign-ins that need a person: in the browser, with a device code, or by typing a code or
//! password.

use serde::{Deserialize, Serialize};

use crate::{AwsKeySource, Config, Keeper, Sessions, Store, Trouble, VaultAuth, aws, hashicorp};

/// What the user has to do to sign a connection in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Sign in through the browser; the app listens for the answer.
    Browser,
    /// Confirm a short code on the AWS page.
    Device,
    /// Type the 6-digit code of the MFA device.
    Code,
    Password,
    /// Paste a new token.
    Token,
    /// Paste a new AppRole Secret ID.
    SecretId,
}

/// A browser sign-in that is waiting.
pub struct Browser {
    /// Address to open in the browser.
    pub url: String,
    pub redirect_uri: String,
    pub(crate) pending: hashicorp::Pending,
}

impl Browser {
    /// Why the address the browser came back with does not belong to this sign-in. A foreign page
    /// can also call the callback address, so such an answer is ignored and does not break the
    /// pending sign-in.
    pub fn stray(&self, returned: &str) -> Option<String> {
        self.pending.stray(returned)
    }
}

/// A device code sign-in that is waiting.
pub struct Device {
    /// A page with the code already filled in, when the provider gives one.
    pub url: String,
    pub code: String,
    /// Milliseconds since 1970.
    pub until: i64,
    /// Seconds between two checks.
    pub interval: u64,
    pub(crate) pending: aws::Pending,
}

impl Keeper {
    /// How to sign this connection in. `None` when there is nothing to sign in to.
    pub fn step(&self, store: &Store) -> Option<Step> {
        match &store.config {
            Config::HashiCorp(vault) => match vault.auth {
                VaultAuth::Oidc { .. } | VaultAuth::Jwt { .. } => Some(Step::Browser),
                VaultAuth::Password { .. } => Some(Step::Password),
                VaultAuth::AppRole { .. } => Some(Step::SecretId),
                VaultAuth::Token { from_file: false } => Some(Step::Token),
                // A token from the `vault` command can only be replaced by that command.
                VaultAuth::Token { from_file: true } => None,
            },
            Config::Aws(config) => {
                if !config.mfa_serial.trim().is_empty() {
                    return Some(Step::Code);
                }
                match &config.keys {
                    AwsKeySource::Profile { profile } => {
                        aws::is_sso(self, profile).then_some(Step::Device)
                    }
                    AwsKeySource::Typed { .. } => None,
                }
            }
            Config::OnePassword(_) | Config::Command(_) => None,
        }
    }

    /// The callback address the user set for this connection. Empty lets the app choose.
    pub fn redirect(store: &Store) -> Option<String> {
        let Config::HashiCorp(vault) = &store.config else {
            return None;
        };
        match &vault.auth {
            VaultAuth::Oidc { redirect, .. } => Some(match redirect.trim() {
                // The very address `vault login` uses, so wherever that command is allowed nothing
                // extra has to be registered.
                "" => "http://localhost:8250/oidc/callback".to_owned(),
                own => own.to_owned(),
            }),
            VaultAuth::Jwt { redirect, .. } => {
                Some(redirect.trim().to_owned()).filter(|own| !own.is_empty())
            }
            _ => None,
        }
    }

    pub async fn begin_browser(
        &self,
        store: &Store,
        redirect_uri: String,
        sessions: &dyn Sessions,
    ) -> Result<Browser, Trouble> {
        let Config::HashiCorp(config) = &store.config else {
            return Err(Trouble::other(
                "this store does not sign in through the browser",
            ));
        };
        let vault = hashicorp::Vault::new(self, store, config, sessions)?;
        vault.begin_browser(redirect_uri).await
    }

    /// `returned` is the address the browser was sent to.
    pub async fn finish_browser(
        &self,
        store: &Store,
        browser: &Browser,
        returned: &str,
        sessions: &dyn Sessions,
    ) -> Result<(), Trouble> {
        let Config::HashiCorp(config) = &store.config else {
            return Err(Trouble::other(
                "this store does not sign in through the browser",
            ));
        };
        if let Some(reason) = browser.stray(returned) {
            return Err(Trouble::other(reason));
        }
        let vault = hashicorp::Vault::new(self, store, config, sessions)?;
        vault.finish_browser(browser, returned).await?;
        self.forget(Some(&store.id));
        Ok(())
    }

    pub async fn begin_device(
        &self,
        store: &Store,
        sessions: &dyn Sessions,
    ) -> Result<Device, Trouble> {
        let Config::Aws(config) = &store.config else {
            return Err(Trouble::other(
                "this store does not sign in with a device code",
            ));
        };
        aws::Aws::new(self, store, config, sessions)
            .begin_device()
            .await
    }

    /// Checks once whether the user has confirmed. `Some` is the number of seconds until the next
    /// check.
    pub async fn poll_device(
        &self,
        store: &Store,
        device: &Device,
        sessions: &dyn Sessions,
    ) -> Result<Option<u64>, Trouble> {
        let Config::Aws(config) = &store.config else {
            return Err(Trouble::other(
                "this store does not sign in with a device code",
            ));
        };
        let aws = aws::Aws::new(self, store, config, sessions);
        let wait = aws.poll_device(device).await?;
        if wait.is_none() {
            self.forget(Some(&store.id));
        }
        Ok(wait)
    }

    /// Signs in with text the user typed: an MFA code or a password. None of it is kept.
    pub async fn enter(
        &self,
        store: &Store,
        typed: &str,
        sessions: &dyn Sessions,
    ) -> Result<(), Trouble> {
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.enter_password(typed).await?;
            }
            Config::Aws(config) => {
                let aws = aws::Aws::new(self, store, config, sessions);
                aws.enter_code(typed).await?;
            }
            Config::OnePassword(_) | Config::Command(_) => {
                return Err(Trouble::other("this store has nothing to type"));
            }
        }
        self.forget(Some(&store.id));
        Ok(())
    }
}
