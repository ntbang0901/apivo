//! Runs each collection of a run in turn, then writes the summary.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
        mpsc::sync_channel,
    },
    time::{Duration, Instant},
};

use apivo_core::Scopes;
use apivo_model::Collection;
use apivo_runner::{RunEnd, RunOptions, Runner};
use apivo_store::{RunConfig, RunCookies};
use tokio::sync::{Notify, oneshot};

use super::{
    course::Leg,
    live::{IDLE, Live, Message, Scene},
    mocked::Mocked,
    past,
    result::{RunCounts, RunEntry, RunState},
    tally::RunSummary,
    writer::{Batch, Totals, Writer},
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::agent,
    domain::{
        asks::Replies,
        history::hide::Hider,
        request::{keep_variables, plan::redactor, report::millis},
    },
};

/// Finished requests not yet written. When full the engine waits.
const WAITING: usize = 16;

/// The part running in one collection.
pub(super) struct Stage {
    pub leg: Leg,
    pub collection: Collection,
    pub places: HashMap<usize, u32>,
    pub options: RunOptions,
}

impl Stage {
    /// Reads variables. Called right before running, to see what the previous collection changed.
    pub fn fill(&mut self, ctx: &Ctx) -> Result<Scopes, ApiError> {
        let layers = &self.leg.layers;
        let variables = match &layers.collection {
            Some(layer) => ctx.stack(std::slice::from_ref(layer))?,
            None => Default::default(),
        };
        self.collection.variables = variables.values.clone();
        let before = Scopes {
            environment: ctx.stack(&layers.environments)?,
            globals: ctx.stack(std::slice::from_ref(&layers.globals))?,
            collection: variables,
            ..Scopes::default()
        };
        self.options.environment = before.environment.clone();
        self.options.globals = before.globals.clone();
        Ok(before)
    }
}

pub(super) struct Drive {
    pub ctx: Ctx,
    pub run: i64,
    pub runner: Runner,
    pub stages: Vec<Stage>,
    pub mocked: Mocked,
    pub environment: Option<String>,
    pub config: RunConfig,
    pub counts: RunCounts,
    pub limit: Option<Duration>,
    pub stop: Arc<Notify>,
    pub replies: Replies,
    /// Where the run's completion is awaited, if anywhere.
    pub done: oneshot::Sender<RunEntry>,
}

impl Drive {
    pub async fn go(mut self) {
        let started = Instant::now();
        let now = Arc::new(AtomicU32::new(IDLE));
        let (out, inbox) = sync_channel(WAITING);
        let writer = Writer {
            ctx: self.ctx.clone(),
            run: self.run,
            inbox,
            now: now.clone(),
            started,
            bodies: self.config.bodies,
            limits: self.ctx.app.settings().history.clone(),
            batch: Batch::default(),
            totals: Totals {
                counts: self.counts,
                ..Totals::default()
            },
        };
        let writing = tokio::task::spawn_blocking(move || writer.work());
        let mut end = Ok(RunState::Completed);
        for stage in std::mem::take(&mut self.stages) {
            let left = self.limit.map(|limit| {
                // With time already up still pass a little, since 0 means unlimited.
                let left = limit.saturating_sub(started.elapsed());
                left.max(Duration::from_nanos(1))
            });
            end = self.stage(stage, left, &now, &out).await;
            if !matches!(end, Ok(RunState::Completed)) {
                break;
            }
        }
        let elapsed = millis(started.elapsed());
        now.store(IDLE, Ordering::Relaxed);
        // The queue may be full, so do not wait on it on a tokio thread.
        let _ = tokio::task::spawn_blocking(move || out.send(Message::End)).await;
        let totals = writing.await.map_err(ApiError::from);
        self.finish(end, totals, elapsed).await;
    }

    async fn stage(
        &self,
        mut stage: Stage,
        left: Option<Duration>,
        now: &Arc<AtomicU32>,
        out: &std::sync::mpsc::SyncSender<Message>,
    ) -> Result<RunState, ApiError> {
        let ctx = &self.ctx;
        let before = stage.fill(ctx)?;
        stage.options.seal = agent::seal_for_run(ctx, &stage.collection, &before);
        let chosen = |id: &str| stage.leg.picks.iter().any(|pick| pick.id == id);
        agent::record_user_send(ctx, &stage.collection, &before, &chosen)?;
        stage.options.detours = self.mocked.detours(&before)?;
        let Stage {
            leg,
            collection,
            places,
            mut options,
        } = stage;
        options.limits.total = left;
        let mut known = redactor(&collection, &before);
        // Rows read from a dataset are learnt as the engine reports each iteration's row.
        for row in options.data.listed() {
            known.learn(&Scopes {
                data: row.clone(),
                ..Scopes::default()
            });
        }
        let hider = Hider::whole(&collection, leg.docs(), known);
        // With concurrent iterations there is no "latest variables" to keep midway. One iteration
        // runs sequentially whatever the thread count.
        let rounds = match options.picks.len() {
            0 => options.iterations,
            picked => u32::try_from(picked).ok(),
        };
        let in_turn = self.config.threads <= 1 || rounds == Some(1);
        let live = Arc::new(Live {
            ctx: ctx.clone(),
            environment: self.environment.clone(),
            scene: Arc::new(Scene::new(collection.clone(), hider)),
            places,
            rows: options.data.clone(),
            beyond: options.beyond,
            now: now.clone(),
            out: out.clone(),
            traces: Mutex::default(),
            last: Mutex::default(),
            keeps_last: self.config.keep_variables && in_turn,
            vault: self.replies.vault.clone(),
        });
        self.replies.overheard.join(live.clone());
        let (state, after) = tokio::select! {
            outcome = self.runner.run(&collection, options, live.clone()) => {
                let outcome = outcome?;
                if let Some(broken) = outcome.broken {
                    return Err(ApiError::refused(broken));
                }
                (state(outcome.end), Some(outcome.scopes))
            }
            () = self.stop.notified() => (RunState::Stopped, live.take_last()),
        };
        if let Some(after) = after.filter(|_| self.config.keep_variables) {
            keep_variables(ctx, &before, &after)?;
        }
        if self.config.cookies == RunCookies::Shared {
            ctx.space()?.save_cookies(&ctx.app)?;
        }
        Ok(state)
    }

    async fn finish(
        self,
        end: Result<RunState, ApiError>,
        totals: Result<Totals, ApiError>,
        elapsed: f64,
    ) {
        let Self {
            ctx,
            run,
            mocked,
            done: waiting,
            ..
        } = self;
        mocked.stop().await;
        let (state, stopped_by) = match end {
            Ok(state) => (state, None),
            Err(error) => (RunState::Interrupted, Some(error.message)),
        };
        let done = ctx
            .blocking(move |ctx| {
                let totals = totals.unwrap_or_else(|error| Totals {
                    error: Some(error.message),
                    ..Totals::default()
                });
                let summary = RunSummary {
                    bodies_dropped: totals.dropped,
                    write_error: totals.error,
                    stopped_by,
                    ..totals.tally.summary()
                };
                let counts = serde_json::to_value(totals.counts)?;
                let summary = serde_json::to_value(summary)?;
                let db = ctx.db();
                db.finish_run(run, state.name(), elapsed, &counts, &summary)?;
                let entry = past::entry(ctx, run)?;
                if entry.monitor.is_none() {
                    db.trim_runs(&ctx.space()?.id, ctx.app.settings().runs.keep.max(1))?;
                }
                Ok(entry)
            })
            .await;
        if let Some(space) = &ctx.space {
            ctx.app.finish_run(run, &space.id);
        }
        match done {
            Ok(entry) => {
                ctx.emit(AppEvent::RunEnded {
                    entry: entry.clone(),
                });
                let _ = waiting.send(entry);
            }
            // If the ending cannot be written the UI must ask again from the start.
            Err(_) => ctx.emit(AppEvent::RunsChanged),
        }
    }
}

fn state(end: RunEnd) -> RunState {
    match end {
        RunEnd::Completed => RunState::Completed,
        RunEnd::StoppedOnFailure => RunState::StoppedOnFailure,
        RunEnd::TimedOut => RunState::TimedOut,
    }
}
