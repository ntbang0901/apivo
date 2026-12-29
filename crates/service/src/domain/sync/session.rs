//! A connected workspace: its sync machine and what the UI needs to know.

use std::{
    collections::VecDeque,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use apivo_local::{ChangeKind, now};
use apivo_sync::{Engine, Trouble, operations, sendable};
use tokio::sync::Notify;

use super::{
    disk::{AppDisk, Memory},
    questions::Undo,
    state::{LinkState, Removal, StopReason},
    view::name_in,
};
use crate::{ApiError, App, ctx::Ctx, space::Space};

#[derive(Default)]
pub(crate) struct Core {
    engine: Option<Engine>,
    memory: Memory,
}

/// State not kept in SQLite.
#[derive(Clone, Default)]
pub(crate) struct Status {
    pub working: bool,
    pub offline: bool,
    pub signed_out: bool,
    pub stopped: Option<StopReason>,
    pub message: Option<String>,
    pub pending: u32,
    pub questions: u32,
    pub held: u32,
    /// Items with a broken file here, so their changes are not sent.
    pub broken: Vec<String>,
    /// ID and name of what stays here until the user reviews the script an agent wrote in it.
    pub unreviewed: Vec<(String, String)>,
    pub removals: Vec<Removal>,
    /// Items with an open conflict.
    pub asking: Vec<String>,
}

pub(crate) struct Session {
    pub workspace: String,
    core: Mutex<Core>,
    /// One sync round at a time.
    pub round: tokio::sync::Mutex<()>,
    /// Work to do now: the user clicked, the server said, or a question was just answered.
    pub wake: Notify,
    /// A workspace file just changed.
    pub local: Notify,
    status: Mutex<Status>,
    /// Recent picks, to undo.
    pub undo: Mutex<VecDeque<Undo>>,
    closed: AtomicBool,
    /// A notification is already waiting for its time.
    pub telling: AtomicBool,
    /// What was last told to the UI.
    pub told: Mutex<Option<LinkState>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn not_connected() -> ApiError {
    ApiError::refused("this workspace is not connected to a server")
}

fn failed(trouble: Trouble) -> ApiError {
    match trouble {
        Trouble::Changed => ApiError::refused("a file changed while syncing; try again"),
        Trouble::Failed(message) => ApiError::refused(message),
    }
}

impl Session {
    pub fn new(workspace: String) -> Self {
        Self {
            workspace,
            core: Mutex::default(),
            round: tokio::sync::Mutex::default(),
            wake: Notify::new(),
            local: Notify::new(),
            status: Mutex::default(),
            undo: Mutex::default(),
            closed: AtomicBool::new(false),
            telling: AtomicBool::new(false),
            told: Mutex::default(),
        }
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    pub fn set_status(&self, change: impl FnOnce(&mut Status)) {
        change(&mut lock(&self.status));
    }

    /// Stops syncing for good. On return no write is running or coming.
    pub fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
        self.wake.notify_one();
        drop(lock(&self.core));
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }

    /// The sync machine if open, for things not touching files.
    pub fn with_open<T>(&self, work: impl FnOnce(&mut Engine) -> T) -> Option<T> {
        lock(&self.core).engine.as_mut().map(work)
    }

    /// Works with the sync machine while holding the workspace file lock.
    pub async fn with_engine<T: Send + 'static>(
        self: &std::sync::Arc<Self>,
        app: &App,
        space: &std::sync::Arc<Space>,
        work: impl FnOnce(&mut Engine, &mut AppDisk<'_>) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, ApiError> {
        let (app, space, session) = (app.clone(), space.clone(), self.clone());
        let done = tokio::task::spawn_blocking(move || {
            let ctx = Ctx {
                app: app.clone(),
                space: Some(space.clone()),
                monitor: None,
                agent: None,
            };
            let mut core = lock(&session.core);
            // An answer arriving after disconnecting must write nothing: the workspace may be
            // connected elsewhere by now.
            if session.is_closed() {
                return Err(not_connected());
            }
            let Core { engine, memory } = &mut *core;
            let done = space.edit_as(&app, Some(ChangeKind::Synced), |files| {
                let mut disk = AppDisk::new(&ctx, files, memory);
                Ok((|| {
                    if engine.is_none() {
                        *engine = Some(Engine::open(&mut disk)?);
                    }
                    let engine = engine.as_mut().ok_or(Trouble::Changed)?;
                    engine.clock(now());
                    let done = work(engine, &mut disk)?;
                    session.note(engine);
                    Ok(done)
                })())
            })?;
            done.map_err(failed)
        });
        done.await?
    }

    fn note(&self, engine: &Engine) {
        let state = engine.state();
        let open = state
            .questions
            .values()
            .filter(|asking| !asking.question.settled);
        let mut asking: Vec<String> = open.map(|asking| asking.question.item.clone()).collect();
        let questions = asking.len();
        asking.sort();
        asking.dedup();
        self.set_status(|status| {
            status.questions = u32::try_from(questions).unwrap_or(u32::MAX);
            status.held = u32::try_from(state.held.len() + state.refused.len()).unwrap_or(u32::MAX);
            status.asking = asking;
        });
    }

    /// Stopped because many items vanished: once all are back carry on; if only some, ask about the
    /// rest.
    pub async fn recheck_removals(
        self: &std::sync::Arc<Self>,
        app: &App,
        space: &std::sync::Arc<Space>,
    ) -> Result<(), ApiError> {
        if self.status().stopped != Some(StopReason::Removals) {
            return Ok(());
        }
        let missing = self
            .with_engine(app, space, |engine, disk| {
                use apivo_sync::Disk;
                let local = disk.snapshot()?;
                Ok(engine.recheck_removals(&local))
            })
            .await?;
        self.set_status(|status| {
            status.removals.retain(|one| missing.contains(&one.id));
            if missing.is_empty() {
                status.stopped = None;
            }
        });
        Ok(())
    }

    /// Counts changes the server has not received, and unreadable files whose changes are unknown.
    pub async fn count_pending(
        self: &std::sync::Arc<Self>,
        app: &App,
        space: &std::sync::Arc<Space>,
    ) -> Result<(), ApiError> {
        let (pending, broken, unreviewed) = self
            .with_engine(app, space, |engine, disk| {
                use apivo_sync::Disk;
                let local = disk.snapshot()?;
                let state = engine.state();
                let unsent = state
                    .questions
                    .values()
                    .filter(|asking| asking.unsent)
                    .count();
                let is_listed = |id: &String| state.held.contains_key(id);
                let broken: Vec<String> = local
                    .iter()
                    .filter(|(id, node)| node.broken && !is_listed(id))
                    .map(|(id, _)| id.clone())
                    .collect();
                // An edit that cannot go counts too. Something that only looks missing does not.
                let mut edits = operations(state, &local);
                edits.retain(|op| !op.delete);
                let unreviewed = edits
                    .iter()
                    .filter(|op| op.content.is_some())
                    .filter_map(|op| Some((op.id.clone(), local.get(&op.id)?)))
                    .filter(|(id, node)| {
                        let base = state.base.get(id).filter(|base| !base.deleted);
                        disk.waits(node, base.map(|base| &base.content))
                    })
                    .map(|(id, node)| (id, name_in(&node.content)))
                    .collect();
                let going = sendable(state, &local, disk);
                let removals = going.iter().filter(|op| op.delete).count();
                Ok((edits.len() + removals + unsent, broken, unreviewed))
            })
            .await?;
        self.set_status(|status| {
            status.pending = u32::try_from(pending).unwrap_or(u32::MAX);
            status.broken = broken;
            status.unreviewed = unreviewed;
        });
        Ok(())
    }
}
