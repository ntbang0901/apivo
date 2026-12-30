//! Everything a running server holds: the store, the configuration and the counters kept only in
//! memory.

use std::{
    collections::HashSet,
    path::Path,
    sync::{Mutex, OnceLock, PoisonError, RwLock, atomic::AtomicI64},
};

use apivo_local::{FileKey, Key, KeySource};

use crate::{
    account::attempts::Attempts,
    audit::{Denials, Refusal},
    changes::Hub,
    clock::Clock,
    config::Config,
    data::Store,
    door::{Call, error::Trouble, limit::Rates},
    log::Log,
    mail::Mailer,
    ops::{
        disk::Disk,
        settings::{self, InForce},
    },
    presence::Presence,
    signin::pending::Pending,
};

const LONGEST_ID: usize = 100;

pub struct App {
    pub config: Config,
    /// Retention and sign-in limits: `server.yaml`, then what the owner changed in the app.
    in_force: RwLock<InForce>,
    /// When a backup was last asked for over the network.
    pub(crate) asked_backup: AtomicI64,
    /// Who has already been handed which backup, as credential and file.
    pub(crate) downloads: Mutex<HashSet<(String, String)>>,
    /// When the database was last read through, and what was wrong. Reading it takes long on a
    /// large server, too long for every visit to its page.
    pub(crate) checked: Mutex<Option<(i64, Option<String>)>>,
    pub store: Store,
    pub clock: Clock,
    pub log: Log,
    pub rates: Rates,
    pub attempts: Attempts,
    /// Seals what must be read back, such as two-factor secrets. Kept beside the data.
    pub key: Key,
    pub denials: Denials,
    /// Browser sign-ins between their steps.
    pub(crate) sign_ins: Pending,
    /// `None` when `server.yaml` names no mail server.
    pub(crate) mail: Option<Mailer>,
    pub changes: Hub,
    pub presence: Presence,
    /// Where free space is asked.
    pub disk: Disk,
    /// When the server started, by its own clock.
    pub started_at: i64,
    /// The server's own ID, which stays when its address changes.
    pub server_id: String,
    /// The address people reach it at, path included. Set once the port is open.
    pub address: OnceLock<String>,
    /// The first part of that address, as a browser writes it in the `Origin` header.
    pub origin: OnceLock<String>,
}

/// What tests can replace.
pub struct Surroundings {
    pub clock: Clock,
    pub log: Log,
    pub rates: Rates,
    pub disk: Disk,
}

impl Default for Surroundings {
    fn default() -> Self {
        Self {
            clock: Clock::default(),
            log: Log::stdout(),
            rates: Rates::default(),
            disk: Disk::default(),
        }
    }
}

impl App {
    /// Opens a store that has been set up and starts a new epoch.
    pub async fn open(dir: &Path, config: Config, around: Surroundings) -> Result<Self, Trouble> {
        let changes = Hub::default();
        let store = Store::open(dir, around.clock.clone(), changes.publisher())?;
        let server_id = store
            .readers
            .read(|db| Ok(db.query_row("SELECT server FROM meta", [], |r| r.get(0))?))
            .await?;
        let mail = config.mail.as_ref().map(Mailer::new).transpose()?;
        let kept = config.clone();
        let in_force = store
            .readers
            .read(move |db| settings::in_force(db, &kept))
            .await?;
        let key = FileKey(dir.join("key"))
            .key()
            .map_err(|error| Trouble::Internal(error.to_string()))?;
        // Before taking any call, so there is no asking why it started.
        store.new_epoch().await?;
        Ok(Self {
            address: OnceLock::new(),
            origin: OnceLock::new(),
            presence: Presence::default(),
            started_at: around.clock.now(),
            in_force: RwLock::new(in_force),
            asked_backup: AtomicI64::default(),
            downloads: Mutex::default(),
            checked: Mutex::default(),
            config,
            clock: around.clock,
            log: around.log,
            rates: around.rates,
            disk: around.disk,
            attempts: Attempts::default(),
            key,
            denials: Denials::default(),
            sign_ins: Pending::default(),
            mail,
            changes,
            server_id,
            store,
        })
    }

    pub fn in_force(&self) -> InForce {
        *self.in_force.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set_in_force(&self, now: InForce) {
        *self
            .in_force
            .write()
            .unwrap_or_else(PoisonError::into_inner) = now;
    }

    /// Records a call refused at the door in the audit log of the caller's team.
    pub fn denied(&self, call: &Call, account: &str, team: Option<String>) {
        // The ID here is written by the caller and can be of any length.
        let short = |id: &str| id.chars().take(LONGEST_ID).collect::<String>();
        let place = match (call.spot.workspace.as_str(), call.spot.item.as_str()) {
            ("", "") => String::new(),
            ("", item) => format!("item:{}", short(item)),
            (workspace, _) => format!("workspace:{}", short(workspace)),
        };
        self.denials.note(
            self.clock.now(),
            &Refusal {
                actor: Some(account.into()),
                credential: call.badge.as_ref().map(|badge| badge.id.clone()),
                team,
                ip: Some(call.ip.to_string()),
                act: format!("denied {}", call.route),
                place,
            },
        );
    }
}
