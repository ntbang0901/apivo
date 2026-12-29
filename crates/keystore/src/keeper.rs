//! Keeps fetched values in memory and fetches them again when they get too old.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::Duration,
};

use s1post_http::Client;
use serde_json::Value;
use tokio::sync::Mutex as AsyncMutex;

use crate::{
    Config, Place, Session, Sessions, Store, Trouble, TroubleKind, aws,
    cache::{Fetched, Held},
    command, hashicorp, onepassword,
    value::extract,
    wire::Wire,
};

/// Folders to look for programs in. `true` searches again from scratch, since the user may have
/// just installed one.
pub type SearchPath = Arc<dyn Fn(bool) -> Vec<PathBuf> + Send + Sync>;

/// What fetching secrets needs from the machine. Passed in so tests never read the user's own.
pub struct Environment {
    pub client: Client,
    pub home: Option<PathBuf>,
    /// The `~/.aws` folder.
    pub aws: Option<PathBuf>,
    pub search_path: SearchPath,
    /// `false` when this build may not run other programs.
    pub processes: bool,
}

/// A value just fetched, and how long it has been held.
#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    pub value: String,
    pub age: Duration,
}

/// One row when browsing a store. Carries no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// The location, or where to browse next when `folder`.
    pub place: String,
    pub folder: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub entries: Vec<Entry>,
    /// Pass back as `after` to see the next page.
    pub next: Option<String>,
}

/// The store answered, and whether the sign-in works.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    pub signed_in: bool,
    pub detail: String,
}

/// What can be known without a network call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// `until` is when the session expires, in milliseconds since 1970.
    Ready {
        until: Option<i64>,
    },
    SignedOut,
    NoCredentials,
}

type Slot = Arc<AsyncMutex<Option<Held>>>;

/// Shared by every fetch: cache, sessions kept only in memory, credentials.
pub struct Keeper {
    client: RwLock<Client>,
    pub(crate) home: Option<PathBuf>,
    pub(crate) aws: Option<PathBuf>,
    pub(crate) search_path: SearchPath,
    processes: bool,
    /// Keyed by connection and document. One lock per document, so several callers make one call.
    documents: Mutex<HashMap<(String, String), Slot>>,
    /// Sessions of connections that do not remember the sign-in.
    memory: Mutex<HashMap<String, Session>>,
    /// Temporary keys derived from the credentials; if lost they are requested again without asking
    /// anyone.
    pub(crate) temporary: Mutex<HashMap<String, Session>>,
    logins: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn stamped(store: &Store, session: Session) -> Session {
    Session {
        opened_on: store.config.destination(),
        ..session
    }
}

/// A sign-in that was still on its way when the user changed the address ends up saved after the
/// change. Its token must not go to the new server.
fn opened_here(store: &Store, session: Option<Session>) -> Option<Session> {
    session.filter(|session| session.opened_on == store.config.destination())
}

impl Keeper {
    pub fn new(environment: Environment) -> Self {
        Self {
            client: RwLock::new(environment.client),
            home: environment.home,
            aws: environment.aws,
            search_path: environment.search_path,
            processes: environment.processes,
            documents: Mutex::default(),
            memory: Mutex::default(),
            temporary: Mutex::default(),
            logins: Mutex::default(),
        }
    }

    /// The network settings just changed.
    pub fn set_client(&self, client: Client) {
        *self.client.write().unwrap_or_else(PoisonError::into_inner) = client;
    }

    pub(crate) fn wire<'a>(&self, store: &'a Store, sessions: &'a dyn Sessions) -> Wire<'a> {
        let client = self.client.read().unwrap_or_else(PoisonError::into_inner);
        Wire {
            client: client.clone(),
            sessions,
            store: &store.name,
            verify_tls: !matches!(&store.config, Config::HashiCorp(vault) if vault.skip_verify),
        }
    }

    pub(crate) fn allowed(&self, store: &Store) -> Result<(), Trouble> {
        if store.config.runs_programs() && !self.processes {
            return Err(Trouble::other(
                "this build is not allowed to run programs on this machine, so this kind of store \
                 cannot be used",
            ));
        }
        Ok(())
    }

    fn slot(&self, store: &str, place: &Place) -> Slot {
        let key = (store.to_owned(), place.document_only().to_string());
        lock(&self.documents).entry(key).or_default().clone()
    }

    /// The value at `place`, fetched again when the held one is older than `max_age`.
    pub async fn read(
        &self,
        store: &Store,
        place: &Place,
        max_age: Duration,
        sessions: &dyn Sessions,
    ) -> Result<Found, Trouble> {
        let (document, age) = self.document(store, place, max_age, sessions).await?;
        let value = extract(&document, place.field.as_deref())?;
        Ok(Found { value, age })
    }

    /// Names of the fields of the document at `place`, empty when it is only a value. The values
    /// are dropped right here.
    pub async fn fields(
        &self,
        store: &Store,
        place: &Place,
        max_age: Duration,
        sessions: &dyn Sessions,
    ) -> Result<Vec<String>, Trouble> {
        let (document, _) = self.document(store, place, max_age, sessions).await?;
        let fields = match document {
            Value::String(text) => serde_json::from_str(&text).unwrap_or_default(),
            other => other,
        };
        let names = fields
            .as_object()
            .map(|fields| fields.keys().cloned().collect());
        Ok(names.unwrap_or_default())
    }

    async fn document(
        &self,
        store: &Store,
        place: &Place,
        max_age: Duration,
        sessions: &dyn Sessions,
    ) -> Result<(Value, Duration), Trouble> {
        self.allowed(store)?;
        let slot = self.slot(&store.id, place);
        // If whoever is fetching is cancelled, the lock is released and the next waiter carries on.
        let mut held = match slot.try_lock() {
            Ok(held) => held,
            Err(_) => {
                // Another send is reading it. This one waits for the store just the same.
                sessions.reading(store, false);
                let held = slot.lock().await;
                sessions.reading(store, true);
                held
            }
        };
        if let Some(held) = held.as_ref().filter(|held| held.is_fresh(max_age)) {
            return Ok((held.value.clone(), held.age()));
        }
        *held = None;
        sessions.reading(store, false);
        let fetched = self.fetch(store, place, sessions).await;
        sessions.reading(store, true);
        let fetched = fetched?;
        if !fetched.volatile {
            *held = Some(Held::of(&fetched));
        }
        Ok((fetched.value, Duration::ZERO))
    }

    async fn fetch(
        &self,
        store: &Store,
        place: &Place,
        sessions: &dyn Sessions,
    ) -> Result<Fetched, Trouble> {
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.read(place).await
            }
            Config::Aws(config) => {
                aws::Aws::new(self, store, config, sessions)
                    .read(place)
                    .await
            }
            Config::OnePassword(config) => {
                onepassword::read(self, store, config, place, sessions).await
            }
            Config::Command(config) => command::read(self, store, config, place, sessions).await,
        }
    }

    fn held<T>(&self, store: &str, place: &Place, read: impl FnOnce(&Held) -> T) -> Option<T> {
        let key = (store.to_owned(), place.document_only().to_string());
        let slot = lock(&self.documents).get(&key)?.clone();
        // Still being fetched counts as not there yet.
        let held = slot.try_lock().ok()?;
        held.as_ref().map(read)
    }

    /// The held value, without a network call.
    pub fn peek(&self, store: &str, place: &Place, max_age: Duration) -> Option<String> {
        let field = place.field.as_deref();
        self.held(store, place, |held| {
            let fresh = held.is_fresh(max_age);
            fresh.then(|| extract(&held.value, field).ok()).flatten()
        })?
    }

    /// How long the value at this location has been held.
    pub fn age(&self, store: &str, place: &Place) -> Option<Duration> {
        self.held(store, place, Held::age)
    }

    /// Drops held values of one connection, or of all connections.
    pub fn forget(&self, store: Option<&str>) {
        match store {
            Some(store) => {
                lock(&self.documents).retain(|(own, _), _| own != store);
                lock(&self.temporary).remove(store);
            }
            None => {
                lock(&self.documents).clear();
                lock(&self.temporary).clear();
            }
        }
    }

    pub fn forget_place(&self, store: &str, place: &Place) {
        lock(&self.documents).remove(&(store.to_owned(), place.document_only().to_string()));
    }

    /// The vault just locked: nothing from external stores may stay in memory.
    pub fn lock_up(&self) {
        self.forget(None);
        lock(&self.memory).clear();
    }

    pub(crate) fn session(&self, store: &Store, sessions: &dyn Sessions) -> Option<Session> {
        let session = match store.remember {
            true => sessions.load(&store.id),
            false => lock(&self.memory).get(&store.id).cloned(),
        };
        opened_here(store, session)
    }

    /// Keeps a key derived from the credentials.
    pub(crate) fn keep_temporary(&self, store: &Store, session: Session) {
        lock(&self.temporary).insert(store.id.clone(), stamped(store, session));
    }

    pub(crate) fn temporary_key(&self, store: &Store) -> Option<Session> {
        opened_here(store, lock(&self.temporary).get(&store.id).cloned())
    }

    /// A sign-in session is being held, including one kept only in memory.
    pub fn has_session(&self, store: &Store, sessions: &dyn Sessions) -> bool {
        self.session(store, sessions).is_some()
    }

    pub(crate) fn keep_session(
        &self,
        store: &Store,
        session: Option<Session>,
        sessions: &dyn Sessions,
    ) {
        let session = session.map(|session| stamped(store, session));
        if store.remember {
            sessions.save(&store.id, session.as_ref());
        } else {
            let mut memory = lock(&self.memory);
            match session {
                Some(session) => memory.insert(store.id.clone(), session),
                None => memory.remove(&store.id),
            };
        }
    }

    /// Held while signing in, so several callers sign in only once.
    pub(crate) fn login_lock(&self, store: &str) -> Arc<AsyncMutex<()>> {
        lock(&self.logins)
            .entry(store.to_owned())
            .or_default()
            .clone()
    }

    pub fn sign_out(&self, store: &Store, sessions: &dyn Sessions) {
        lock(&self.memory).remove(&store.id);
        sessions.save(&store.id, None);
        self.forget(Some(&store.id));
    }

    pub fn status(&self, store: &Store, sessions: &dyn Sessions) -> Status {
        match &store.config {
            Config::HashiCorp(config) => hashicorp::status(self, store, config, sessions),
            Config::Aws(config) => aws::Aws::new(self, store, config, sessions).status(),
            Config::OnePassword(config) => onepassword::status(store, config),
            Config::Command(_) => Status::Ready { until: None },
        }
    }

    pub async fn browse(
        &self,
        store: &Store,
        at: &str,
        after: Option<&str>,
        query: &str,
        sessions: &dyn Sessions,
    ) -> Result<Page, Trouble> {
        self.allowed(store)?;
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.browse(at, query).await
            }
            Config::Aws(config) => {
                let aws = aws::Aws::new(self, store, config, sessions);
                aws.browse(at, after, query).await
            }
            Config::OnePassword(config) => {
                onepassword::browse(self, store, config, at, query, sessions).await
            }
            Config::Command(_) => Err(Trouble::new(
                TroubleKind::Other,
                "a command store cannot be browsed. Type the name into the location box",
            )),
        }
    }

    /// Whether it can be reached, and whether the sign-in works.
    pub async fn check(&self, store: &Store, sessions: &dyn Sessions) -> Result<Reach, Trouble> {
        self.allowed(store)?;
        match &store.config {
            Config::HashiCorp(config) => {
                hashicorp::Vault::new(self, store, config, sessions)?
                    .check()
                    .await
            }
            Config::Aws(config) => aws::Aws::new(self, store, config, sessions).check().await,
            Config::OnePassword(config) => onepassword::check(self, store, config, sessions).await,
            Config::Command(config) => command::check(self, config),
        }
    }

    /// The full path of the location, once the mount of the secret is known. Other stores keep the
    /// text as it is.
    pub async fn resolve(
        &self,
        store: &Store,
        place: &Place,
        sessions: &dyn Sessions,
    ) -> Result<Place, Trouble> {
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.full(place).await
            }
            _ => Ok(place.clone()),
        }
    }
}
