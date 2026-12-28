//! The vault: supplies values for `{{vault:name}}` and `pm.vault`, then keeps them so they only reach
//! allowed hosts.

mod guard;
mod hosts;
mod shelf;

use std::{
    borrow::Cow,
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use async_trait::async_trait;
use s1post_model::RequestDef;
use s1post_script::{Phase, VaultCall};
use serde_json::Value;

pub(crate) use guard::{Carried, HostGuard, Tracer, machine};
pub use hosts::{HostRule, allows};

use crate::{plan::ItemInfo, redact::Redactor};

/// `{{vault:name}}` is a vault item.
pub const VAULT_PREFIX: &str = "vault:";

/// This machine's vault, supplied by the host. Each run has its own, so it remembers what the user
/// answered during the run.
#[async_trait]
pub trait Vault: fmt::Debug + Send + Sync {
    /// The value to put into a request. `None` when there is no usable item of this name. May wait for the
    /// user to unlock. The error is a sentence telling why the request cannot be sent.
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String>;

    /// Names about to be asked in turn, so a host that needs the network can fetch them together. Asks
    /// nothing and reports no error: `secret` does that later.
    async fn warm(&self, _names: &[String]) {}

    /// `pm.vault`. May wait for permission. `Set` returns the item just set, so its value also only
    /// reaches the hosts the item allows.
    async fn script(
        &self,
        asker: &ScriptAsker,
        call: VaultCall,
    ) -> Result<Option<VaultSecret>, String>;
}

/// A script asking for something that needs permission.
#[derive(Clone, Debug)]
pub struct ScriptAsker {
    pub item: Arc<ItemInfo>,
    pub phase: Phase,
    /// Name of the collection, folder or request holding the script.
    pub owner: String,
    pub source: Arc<str>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct VaultSecret {
    pub name: String,
    pub value: String,
    /// Empty means anywhere.
    pub hosts: Vec<HostRule>,
}

impl VaultSecret {
    /// `domains` as stored. An unreadable line is an error, since skipping it could empty the list, which
    /// means sending anywhere.
    pub fn new(name: &str, value: String, domains: &[String]) -> Result<Self, String> {
        let rules = domains.iter().map(|domain| HostRule::parse(domain));
        let hosts = rules
            .collect::<Result<_, _>>()
            .map_err(|error| format!("vault item \"{name}\": {error}"))?;
        Ok(Self {
            name: name.to_owned(),
            value,
            hosts,
        })
    }
}

/// Written by hand so the value cannot leak into logs.
impl fmt::Debug for VaultSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VaultSecret")
            .field("name", &self.name)
            .field("hosts", &self.hosts)
            .finish_non_exhaustive()
    }
}

/// What was taken from the vault to get a token for a request. It does not travel with the request, so
/// it has its own host list to check: the token provider.
#[derive(Clone, Default)]
pub struct LoginSecrets {
    pub(crate) items: Vec<VaultSecret>,
    /// Values functions computed from vault items.
    pub(crate) computed: Vec<String>,
}

/// Written by hand so the value cannot leak into logs.
impl fmt::Debug for LoginSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginSecrets")
            .field("items", &self.items)
            .finish_non_exhaustive()
    }
}

/// Values taken for one request, by item name.
pub(crate) type Taken = BTreeMap<String, Option<VaultSecret>>;

/// Every value that left the vault in this run. Scripts can copy them anywhere, so they must be findable
/// in every later request.
#[derive(Debug, Default)]
pub(crate) struct Released(Mutex<Known>);

#[derive(Debug, Default)]
struct Known {
    all: Redactor,
    secrets: Vec<(VaultSecret, Redactor)>,
}

impl Released {
    pub fn add(&self, secret: &VaultSecret) {
        let mut known = self.lock();
        if known.secrets.iter().any(|(old, _)| old == secret) {
            return;
        }
        known.all.hide_encoded(&secret.value);
        let mut finder = Redactor::new();
        finder.hide_encoded(&secret.value);
        // The host list just changed, so only the new one applies.
        known
            .secrets
            .retain(|(old, _)| old.name != secret.name || old.value != secret.value);
        known.secrets.push((secret.clone(), finder));
    }

    /// A value a function computed from a vault item. Some functions only change the spelling, so it must
    /// be hidden like the secret itself.
    pub fn hide(&self, computed: &str) {
        self.lock().all.hide_encoded(computed);
    }

    /// Items whose value is somewhere in the headers of `def`.
    pub fn found_in(&self, def: &RequestDef) -> Vec<VaultSecret> {
        let known = self.lock();
        let holds = |finder: &Redactor| {
            let mut texts = def
                .headers
                .iter()
                .filter_map(|header| header.value.as_deref());
            texts.any(|text| matches!(finder.known(text), Cow::Owned(_)))
        };
        let found = known.secrets.iter().filter(|(_, finder)| holds(finder));
        found.map(|(secret, _)| secret.clone()).collect()
    }

    /// The request JSON scripts and reports read. A script without permission does not see the values.
    pub fn masked(&self, value: Value) -> Value {
        let known = self.lock();
        if known.secrets.is_empty() {
            return value;
        }
        known.all.known_value(value)
    }

    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
