//! External secret stores: connections, sign-in, and values for linked vault items.

mod desk;
mod fetch;
mod flow;
mod link;
mod list;
mod look;
mod manage;
mod signin;
mod unattended;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use s1post_http::Client;
use s1post_keystore::{Environment, Keeper};

use crate::{
    ApiError, App, Shell, domain::command_line::search_path, network, route::Route, space::lock,
};

pub(crate) use desk::Desk;
pub use fetch::StaleSecret;
pub(crate) use fetch::{Outside, fetch, peek, warm};
pub(crate) use flow::SignInFlows;
pub(crate) use link::{describe_links, link_error};
pub use signin::KeystoreSignInView;
pub(crate) use unattended::{blocks_unattended, needs_screen, signed_out};

/// A failure to fetch a value starts with one of these two, followed by the store name. The UI
/// relies on them to offer a fix button.
pub(crate) const FETCH_FAILED: &str = "could not get the value from store \"";
pub(crate) const SIGN_IN_NEEDED: &str = "not signed in to store \"";

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = list::routes();
    routes.extend(manage::routes());
    routes.extend(look::routes());
    routes.extend(signin::routes());
    routes.extend(link::routes());
    routes
}

/// The external store state that lives only in memory. Connections are machine-wide, so it belongs
/// to the app, not a workspace.
#[derive(Default)]
pub(crate) struct Keystores {
    keeper: OnceLock<Arc<Keeper>>,
    path: Arc<ProgramPath>,
    pub(crate) flows: SignInFlows,
    /// The latest failed fetch of each connection, and when.
    failed: Mutex<HashMap<String, (String, i64)>>,
    /// Age used instead of [`fetch::STALE`] in tests.
    stale_after: OnceLock<Duration>,
}

/// The command search path asked of the shell once.
#[derive(Default)]
struct ProgramPath(Mutex<Option<Vec<PathBuf>>>);

impl ProgramPath {
    fn get(&self, shell: &Shell, again: bool) -> Vec<PathBuf> {
        let mut found = lock(&self.0);
        match &*found {
            Some(path) if !again => path.clone(),
            _ => {
                let path = search_path(shell);
                *found = Some(path.clone());
                path
            }
        }
    }
}

impl Keystores {
    fn note(&self, store: &str, problem: Option<&str>) {
        let mut failed = lock(&self.failed);
        match problem {
            Some(problem) => {
                failed.insert(store.to_owned(), (problem.to_owned(), s1post_local::now()));
            }
            None => {
                failed.remove(store);
            }
        }
    }

    fn failure(&self, store: &str) -> Option<(String, i64)> {
        lock(&self.failed).get(store).cloned()
    }

    /// The vault was just locked.
    pub fn lock_up(&self) {
        if let Some(keeper) = self.keeper.get() {
            keeper.lock_up();
        }
    }

    pub fn forget(&self, store: Option<&str>) {
        if let Some(keeper) = self.keeper.get() {
            keeper.forget(store);
        }
    }

    /// Network settings just changed.
    pub fn use_network(&self, client: impl FnOnce() -> Result<Client, ApiError>) {
        if let Some(keeper) = self.keeper.get()
            && let Ok(client) = client()
        {
            keeper.set_client(client);
        }
    }
}

impl App {
    /// So tests need not wait for values to age. Only the first call counts.
    pub fn use_stale_after(&self, age: Duration) {
        let _ = self.keystores().stale_after.set(age);
    }

    pub(crate) fn keystore_client(&self) -> Result<Client, ApiError> {
        let config = network::client(self, &self.settings())?;
        Client::new(config).map_err(|error| ApiError::refused(error.to_string()))
    }

    /// The app-wide value holder, built on first need.
    pub(crate) fn keeper(&self) -> Result<Arc<Keeper>, ApiError> {
        let stores = self.keystores();
        if let Some(keeper) = stores.keeper.get() {
            return Ok(keeper.clone());
        }
        let shell = self.shell().clone();
        let found = stores.path.clone();
        let processes = !matches!(shell, Shell::Off);
        let environment = Environment {
            client: self.keystore_client()?,
            home: self.home().map(|(home, _)| home),
            aws: self.aws(),
            search_path: Arc::new(move |again| found.get(&shell, again)),
            processes,
        };
        let keeper = Arc::new(Keeper::new(environment));
        Ok(stores.keeper.get_or_init(|| keeper).clone())
    }

    /// Directories searched for programs.
    fn program_path(&self, again: bool) -> Vec<PathBuf> {
        self.keystores().path.get(self.shell(), again)
    }

    /// Longest a fetched value is kept.
    pub(crate) fn keystore_max_age(&self) -> Duration {
        let minutes = self.settings().vault.store_cache_min.min(60);
        Duration::from_secs(u64::from(minutes) * 60)
    }
}
