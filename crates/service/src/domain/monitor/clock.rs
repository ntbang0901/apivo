//! The clock: runs when due, records missed times. The app holds it while open; otherwise the
//! background process calls [`App::tick`]. Only the holder of `monitor.lock` runs schedules.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};

use apivo_local::now;
use apivo_monitor::{Awake, keep_responsive};
use serde_json::json;
use tokio::{sync::Semaphore, task::JoinSet};

use super::{background, conditions::wall_clock, due::pass, locks};
use crate::{ApiError, App, AppEvent, domain::command_line, space::lock};

/// Wake at least this often. tokio's clock stops during sleep, so never wait long.
const WAKE: Duration = Duration::from_secs(15);

/// When another process holds the clock, retry after this.
const RETRY: Duration = Duration::from_secs(2);

const AT_ONCE: usize = 4;

pub(crate) struct Clock {
    /// The lock saying this process holds the clock.
    held: Mutex<Option<locks::Held>>,
    pub(super) at_once: Arc<Semaphore>,
    /// Monitors whose time came while the previous run was still going.
    pub(super) waited: Mutex<HashSet<(String, String)>>,
    /// Slots already taken by a run waiting for the network, for its turn, or running.
    pub(super) pending: Mutex<HashMap<(String, String), i64>>,
    /// Scheduled although off on this machine, with the last claimed slot.
    pub(super) extra: Mutex<HashMap<(String, String), i64>>,
    /// Only run monitors of these workspaces. `None` means all.
    pub(super) only: Mutex<Option<HashSet<String>>>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            held: Mutex::default(),
            at_once: Arc::new(Semaphore::new(AT_ONCE)),
            waited: Mutex::default(),
            pending: Mutex::default(),
            extra: Mutex::default(),
            only: Mutex::default(),
        }
    }
}

impl App {
    /// One clock tick at time `at`, waiting for every run it starts. Does nothing when another
    /// process holds the clock.
    ///
    /// Keeps checking while waiting: the system calls no other process while this one lives, so a
    /// long run would hold back every other monitor.
    pub async fn tick(&self, at: i64) -> Result<(), ApiError> {
        self.mark_tick()?;
        if !self.own_clock()? {
            return Ok(());
        }
        let called = now();
        // Not measured with the monotonic clock: this process may live across a sleep.
        let started = wall_clock(self);
        let mut running = JoinSet::new();
        loop {
            let now_at = at.saturating_add((wall_clock(self) - started).max(0));
            let found = pass(self, now_at).await;
            let (runs, next, failed) = match found {
                Ok(pass) => (pass.runs, pass.next, None),
                // Runs in progress must still finish.
                Err(error) => (vec![], None, Some(error)),
            };
            for run in runs {
                running.spawn(run);
            }
            if running.is_empty() {
                return failed.map_or(Ok(()), Err);
            }
            // Check again after each run, since that monitor may have come due while running.
            tokio::select! {
                _ = running.join_next() => {}
                () = tokio::time::sleep(pause(next, now_at)) => {}
            }
            self.mark_tick()?;
            // Just after background runs are turned off, finish the current run and start no new
            // one: crontab and systemd cannot stop a process they called.
            if background::turned_off_since(self, called)? {
                while running.join_next().await.is_some() {}
                return Ok(());
            }
        }
    }

    /// Where background runs are enabled reads this to know the system really called.
    fn mark_tick(&self) -> Result<(), ApiError> {
        let mark = json!({ "at": now(), "version": env!("CARGO_PKG_VERSION") });
        Ok(self.db().set_state("", "monitorTick", Some(&mark))?)
    }

    /// Holds the clock until the app quits. Must be called inside tokio.
    pub fn keep_time(&self) {
        self.hear_others();
        // A workspace-limited `monitor watch` is not the app, so background runs must not point at
        // it.
        if lock(&self.clock().only).is_none() {
            let installed = self.clone();
            tokio::task::spawn_blocking(move || {
                command_line::follow_rename(&installed);
                background::repoint(&installed);
            });
        }
        let app = self.downgrade();
        tokio::spawn(async move {
            let mut ready: Option<Awake> = None;
            loop {
                let Some(app) = app.upgrade() else { return };
                let pause = match wake(&app).await {
                    Ok(wake) => {
                        // With a monitor waiting for its time, ask the system not to throttle the
                        // app.
                        ready = match wake.has_enabled {
                            true => ready.or_else(|| Some(keep_responsive())),
                            false => None,
                        };
                        wake.pause
                    }
                    Err(error) => {
                        app.diary()
                            .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
                        WAKE
                    }
                };
                drop(app);
                tokio::time::sleep(pause).await;
            }
        });
    }

    /// Tells windows when another process wrote data, such as a background run.
    pub fn hear_others(&self) {
        let app = self.downgrade();
        tokio::spawn(async move {
            let mut seen = None;
            loop {
                let Some(app) = app.upgrade() else { return };
                // Remembered even with no listener, so a window connecting right after does not
                // miss the write.
                if let Ok(version) = app.db().data_version()
                    && seen
                        .replace(version)
                        .is_some_and(|before| before != version)
                    && app.is_heard()
                {
                    app.emit(None, AppEvent::MonitorsChanged);
                    app.emit(None, AppEvent::RunsChanged);
                }
                drop(app);
                tokio::time::sleep(RETRY).await;
            }
        });
    }

    /// Holds the clock only for these workspaces, and also runs the monitors in `also` although off
    /// on this machine.
    pub fn watch_only(&self, only: Option<HashSet<String>>, also: Vec<(String, String)>) {
        *lock(&self.clock().only) = only;
        let from = now();
        *lock(&self.clock().extra) = also.into_iter().map(|key| (key, from)).collect();
    }

    /// Whether this process holds the clock. Takes it when nobody does.
    pub fn own_clock(&self) -> Result<bool, ApiError> {
        let mut held = lock(&self.clock().held);
        if held.is_none() {
            *held = locks::try_take(&self.data_dir().join("monitor.lock"))?;
        }
        Ok(held.is_some())
    }
}

struct Wake {
    pause: Duration,
    has_enabled: bool,
}

async fn wake(app: &App) -> Result<Wake, ApiError> {
    if !app.own_clock()? {
        return Ok(Wake {
            pause: RETRY,
            has_enabled: false,
        });
    }
    let pass = pass(app, now()).await?;
    Ok(Wake {
        pause: pause(pass.next, now()),
        has_enabled: pass.has_enabled,
    })
}

/// Sleeps until just after slot `next`, but at most [`WAKE`].
fn pause(next: Option<i64>, now: i64) -> Duration {
    // A slot arriving during the check is already before `now`.
    let until = next.map(|next| u64::try_from(next - now).unwrap_or_default());
    until
        .map_or(WAKE, |left| Duration::from_millis(left + 20))
        .min(WAKE)
}
