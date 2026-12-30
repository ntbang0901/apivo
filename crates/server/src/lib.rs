//! apivo's self-hosted server: keeps the team's shared copy.
//!
//! From the outside in: `listen` accepts connections, `door` asks for keys and rights, `sync` and
//! `account` do the work, `data` writes to disk. Rights are asked in exactly one place, the
//! `apivo-access` crate.

pub mod account;
mod app;
pub mod audit;
mod changes;
pub mod clock;
pub mod command;
pub mod config;
pub mod data;
pub mod door;
mod hello;
mod invite;
mod listen;
pub mod log;
mod mail;
pub mod ops;
mod overview;
mod presence;
mod random;
mod signin;
pub mod sync;
#[cfg(feature = "testing")]
pub mod testing;
pub mod tls;

use std::{path::Path, sync::Arc, time::Duration};

pub use app::{App, Surroundings};
use config::Config;
use door::{Endpoint, error::Trouble};

/// Every route of the server. The router, the `doors` command and OpenAPI are all built from this
/// one list.
pub fn endpoints() -> Vec<Endpoint> {
    [
        hello::endpoints(),
        account::endpoints(),
        sync::endpoints(),
        changes::endpoints(),
        audit::endpoints(),
        overview::endpoints(),
        ops::api::endpoints(),
        signin::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A listening server.
pub struct Running {
    pub app: Arc<App>,
    listening: listen::Listening,
    chores: tokio::task::JoinHandle<()>,
    backups: tokio::task::JoinHandle<()>,
}

impl Running {
    pub fn address(&self) -> std::net::SocketAddr {
        self.listening.address
    }

    /// Shuts down gently: stops accepting, waits for running calls, writes the rest of the log,
    /// then closes the store.
    pub async fn stop(self) {
        self.listening.stop().await;
        self.chores.abort();
        let _ = self.chores.await;
        self.backups.abort();
        let _ = self.backups.await;
        ops::heartbeat::Heartbeat::remove(&self.app.store.dir);
        let after = self.app.clock.now() + 60_000;
        if let Err(error) = self.app.denials.flush(&self.app.store.writer, after).await {
            self.app
                .log
                .error(self.app.clock.now(), None, &error.to_string());
        }
    }
}

/// Opens the store in `dir` and starts a new epoch before opening the port.
pub async fn start(dir: &Path, config: Config, around: Surroundings) -> Result<Running, Trouble> {
    if !command::is_set_up(dir)? {
        return Err(Trouble::conflict(
            "the data folder has not been set up yet; run apivo-server setup first",
        ));
    }
    let tls = tls::Tls::open(dir, &config)?.map(Arc::new);
    let app = Arc::new(App::open(dir, config, around).await?);
    let router = door::router(&app, endpoints());
    let listening = listen::listen(app.clone(), router, tls.clone()).await?;
    let chores = tokio::spawn(chores(app.clone(), tls));
    // Its own task: copying gigabytes must not hold up the other chores.
    let backups = tokio::spawn(backups(app.clone()));
    Ok(Running {
        app,
        listening,
        chores,
        backups,
    })
}

const EVERY: Duration = Duration::from_secs(60);

/// Makes the automatic backups and says when the disk runs low.
async fn backups(app: Arc<App>) {
    let mut was_low = false;
    let mut tick = tokio::time::interval(EVERY);
    loop {
        tick.tick().await;
        let now = app.clock.now();
        let space = app.disk.space(&app.store.dir);
        let low = space.is_some_and(|space| space.free < ops::disk::LOW);
        if low && !was_low {
            app.log.error(
                now,
                None,
                "the disk of the data folder is running low on space",
            );
        }
        was_low = low;
        if let Err(error) = ops::schedule::tick(&app).await {
            app.log.error(now, None, &error.to_string());
        }
    }
}

/// Periodic work: clean up at start and daily, write refused calls, reread a changed certificate.
async fn chores(app: Arc<App>, tls: Option<Arc<tls::Tls>>) {
    let mut cleaned_on = None;
    let mut tick = tokio::time::interval(EVERY);
    loop {
        tick.tick().await;
        let now = app.clock.now();
        let report = |error: Trouble| app.log.error(now, None, &error.to_string());
        if cleaned_on != Some(now / clock::DAY) {
            cleaned_on = Some(now / clock::DAY);
            if let Err(error) = data::clean::clean(&app.store, app.in_force().keep.into()).await {
                report(error);
            }
        }
        if let Err(error) = app.denials.flush(&app.store.writer, now).await {
            report(error);
        }
        if let Some(Err(error)) = tls.as_ref().map(|tls| tls.reload()) {
            report(error);
        }
        if let Err(error) = ops::heartbeat::Heartbeat::of(&app).write(&app.store.dir) {
            report(error);
        }
    }
}
