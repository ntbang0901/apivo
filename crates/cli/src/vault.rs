//! This machine's vault, shared with the app.

use std::{collections::HashMap, fs, sync::Arc};

use anyhow::{Context, Result, anyhow, bail};
use apivo_http::ClientConfig;
use apivo_keystore::Keeper;
use apivo_local::{
    Db, DbError, FileKey, Key, VaultItem, VaultLink, check_vault_name, home, vault_name,
};
use apivo_runner::{ScriptAsker, Vault, VaultSecret};
use apivo_script::VaultCall;
use async_trait::async_trait;
use tokio::sync::{Mutex, OnceCell};

use crate::{
    ask::{Answer, hidden},
    keystore::{self, Desk},
    machine::data_dir,
    problem,
};

pub const PASSWORD: &str = "APIVO_VAULT_PASSWORD";

/// The vault password given in the environment, if any.
pub fn given_password() -> Option<String> {
    let given = apivo_core::env_var("VAULT_PASSWORD")?;
    given.into_string().ok()
}
const TRIES: usize = 3;

/// `None` when this machine has no vault yet.
pub fn open() -> Result<Option<Db>> {
    let dir = data_dir()?;
    if !home::database_in(&dir).exists() {
        return Ok(None);
    }
    open_in(&dir).map(Some)
}

pub fn open_or_create() -> Result<Db> {
    let dir = data_dir()?;
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    open_in(&dir)
}

fn open_in(dir: &std::path::Path) -> Result<Db> {
    Db::open_beside(&home::database_in(dir), Arc::new(FileKey(dir.join("key"))))
        .with_context(|| format!("cannot open the vault in {}", dir.display()))
}

/// Unlocks the vault. A password comes from the environment variable if set, otherwise from the terminal.
pub async fn unlock(db: &Arc<Db>) -> Result<Key> {
    if let Some(key) = db.vault_key()? {
        return Ok(key);
    }
    if let Some(password) = given_password() {
        return check(db, password)
            .await?
            .ok_or_else(|| anyhow!("the password in {PASSWORD} does not unlock the vault"));
    }
    let mut prompt = "Vault password: ";
    for _ in 0..TRIES {
        match hidden(prompt).await {
            Answer::Typed(password) => {
                if let Some(key) = check(db, password).await? {
                    return Ok(key);
                }
            }
            Answer::Cancelled => bail!("the vault stays locked because no password was given"),
            Answer::Nobody => {
                bail!(
                    "the vault is locked. Set the vault password in the environment variable {PASSWORD}"
                )
            }
        }
        prompt = "Wrong password. Try again: ";
    }
    bail!("the vault stays locked after {TRIES} wrong passwords")
}

/// `None` when the password is wrong. Deriving the key takes nearly a second, so it runs on another thread.
async fn check(db: &Arc<Db>, password: String) -> Result<Option<Key>> {
    let db = db.clone();
    let opened = tokio::task::spawn_blocking(move || db.unlock_vault(&password));
    Ok(opened.await??)
}

/// The vault for `run` and `send`. Opened, and the password asked, only when a request needs it.
#[derive(Default)]
pub struct MachineVault {
    allows_scripts: bool,
    /// The run's proxy and certificates, used for external stores too.
    network: ClientConfig,
    opened: Mutex<Opened>,
    keeper: OnceCell<Keeper>,
}

#[derive(Default)]
struct Opened {
    db: Option<Arc<Db>>,
    key: Option<Key>,
    /// Why it could not be opened. Not asked again on each request.
    refused: Option<String>,
    /// By connection and location: once an external store has failed, later requests do not wait again.
    failed: HashMap<(String, String), String>,
}

fn said(error: impl Into<anyhow::Error>) -> String {
    problem::explain(&error.into())
}

impl MachineVault {
    pub fn new(allows_scripts: bool, network: ClientConfig) -> Self {
        Self {
            allows_scripts,
            network,
            ..Self::default()
        }
    }

    /// Parallel requests needing one item queue here, so one error is only waited for once.
    async fn linked(
        &self,
        db: &Arc<Db>,
        key: Key,
        item: &VaultItem,
        link: &VaultLink,
    ) -> Result<String, String> {
        let keeper = self
            .keeper
            .get_or_try_init(|| async { keystore::keeper(self.network.clone()) })
            .await?;
        let desk = Desk {
            db: db.clone(),
            key,
        };
        let place = (link.store.clone(), link.place.clone());
        let mut opened = self.opened.lock().await;
        if let Some(why) = opened.failed.get(&place) {
            return Err(why.clone());
        }
        let found = keystore::fetch(keeper, &desk, item, link).await;
        if let Err(why) = &found {
            opened.failed.insert(place, why.clone());
        }
        found
    }

    async fn key(&self, db: &Arc<Db>, name: &str) -> Result<Key, String> {
        // Held while asking, so several callers ask only once.
        let mut opened = self.opened.lock().await;
        if let Some(key) = &opened.key {
            return Ok(key.clone());
        }
        if opened.refused.is_none() {
            match unlock(db).await {
                Ok(key) => {
                    opened.key = Some(key.clone());
                    return Ok(key);
                }
                Err(error) => opened.refused = Some(said(error)),
            }
        }
        let why = opened.refused.as_deref().unwrap_or_default();
        Err(format!("could not get \"{name}\": {why}"))
    }

    /// `None` when this machine has no vault, unless `creates`.
    async fn db(&self, creates: bool) -> Result<Option<Arc<Db>>, String> {
        let mut opened = self.opened.lock().await;
        if opened.db.is_none() {
            let db = if creates {
                open_or_create().map(Some)
            } else {
                open()
            };
            opened.db = db.map_err(said)?.map(Arc::new);
        }
        Ok(opened.db.clone())
    }

    async fn read(&self, db: &Arc<Db>, item: &VaultItem) -> Result<Option<VaultSecret>, String> {
        let key = self.key(db, &item.name).await?;
        let value = match &item.link {
            Some(link) => Some(self.linked(db, key, item, link).await?),
            None => db.vault_value(&key, &item.id).map_err(said)?,
        };
        let Some(value) = value else {
            return Ok(None);
        };
        db.touch_vault_item(&item.id).map_err(said)?;
        VaultSecret::new(&item.name, value, &item.domains).map(Some)
    }
}

#[async_trait]
impl Vault for MachineVault {
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String> {
        let Some(db) = self.db(false).await? else {
            return Ok(None);
        };
        let item = db.vault_item(&vault_name(name)).map_err(said)?;
        match item.filter(|item| item.enabled && item.has_value) {
            Some(item) => self.read(&db, &item).await,
            None => Ok(None),
        }
    }

    async fn script(
        &self,
        _: &ScriptAsker,
        call: VaultCall,
    ) -> Result<Option<VaultSecret>, String> {
        if !self.allows_scripts {
            return Err(
                "scripts may not use the vault from the command line. Add --allow-vault-scripts if you trust every script in it".into(),
            );
        }
        match call {
            VaultCall::Get { key } => self.secret(&key).await,
            VaultCall::Set { key: name, value } => {
                let name = vault_name(&name);
                check_vault_name(&name)?;
                let Some(db) = self.db(true).await? else {
                    return Ok(None);
                };
                let key = self.key(&db, &name).await?;
                let domains = db.put_vault_value(&key, &name, &value).map_err(said)?;
                VaultSecret::new(&name, value, &domains).map(Some)
            }
            VaultCall::Unset { key: name } => {
                let name = vault_name(&name);
                if let Some(db) = self.db(false).await?
                    && let Some(item) = db.vault_item(&name).map_err(said)?
                {
                    if item.link.is_some() {
                        return Err(said(DbError::Linked(item.name)));
                    }
                    self.key(&db, &name).await?;
                    db.remove_vault_items(&[item.id]).map_err(said)?;
                }
                Ok(None)
            }
        }
    }
}

impl std::fmt::Debug for MachineVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MachineVault").finish_non_exhaustive()
    }
}
