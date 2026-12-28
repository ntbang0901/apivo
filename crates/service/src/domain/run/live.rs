//! Listens to the engine during a run and collects everything per request. The heavy work is left
//! to the writer.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
        mpsc::SyncSender,
    },
};

use s1post_core::{Scope, Scopes};
use s1post_model::Collection;
use s1post_runner::{
    Beyond, Delivery, Event, ItemOutcome, ItemReport, Lane, Listener, Redactor, Reveal, Rows,
    Source,
};
use s1post_script::LogLevel;
use serde_json::Value;

use crate::{
    ctx::Ctx,
    domain::{
        history::hide::Hider,
        request::{failure::Barred, owner::Owners},
        vault::VaultReplies,
    },
    space::lock,
};

/// Console lines kept per request.
const LINES: usize = 500;
/// No request has run yet.
pub(super) const IDLE: u32 = u32::MAX;

/// What the writer needs to build results for one collection's requests.
pub(super) struct Scene {
    pub collection: Collection,
    pub hider: Mutex<Hider>,
    owners: Mutex<HashMap<String, Owners>>,
}

impl Scene {
    pub fn new(collection: Collection, hider: Hider) -> Self {
        Self {
            collection,
            hider: Mutex::new(hider),
            owners: Mutex::default(),
        }
    }

    pub fn owners(&self, id: &str) -> Owners {
        let mut known = lock(&self.owners);
        let find = || Owners::of(&self.collection, id);
        known.entry(id.to_owned()).or_insert_with(find).clone()
    }
}

pub(super) enum Line {
    Log(LogLevel, Vec<Value>),
    Warning(String),
    Sent(Source, Delivery),
    Retried(Arc<ItemReport>),
}

/// Everything that happened to the request running in one lane.
#[derive(Default)]
pub(super) struct Trace {
    /// Exchanges of the request itself, last attempt.
    pub own: Vec<Delivery>,
    /// What the vault held back on the last attempt.
    pub barred: Barred,
    pub lines: Vec<Line>,
    /// Lines dropped as too many.
    pub more: u32,
}

impl Trace {
    fn add(&mut self, line: Line) {
        if self.lines.len() < LINES {
            self.lines.push(line);
        } else {
            self.more += 1;
        }
    }
}

pub(super) struct Done {
    pub scene: Arc<Scene>,
    /// Position in the whole run's request list.
    pub item: u32,
    pub report: Arc<ItemReport>,
    /// The data row of this request's iteration.
    pub row: Scope,
    pub trace: Trace,
}

pub(super) enum Message {
    Done(Box<Done>),
    End,
}

pub(super) struct Live {
    pub ctx: Ctx,
    pub environment: Option<String>,
    pub scene: Arc<Scene>,
    /// From the position in the collection to the position in the run's list.
    pub places: HashMap<usize, u32>,
    pub rows: Rows,
    pub beyond: Beyond,
    pub now: Arc<AtomicU32>,
    pub out: SyncSender<Message>,
    pub traces: Mutex<HashMap<Lane, Trace>>,
    /// Variables after the latest script, kept when the user stops.
    pub last: Mutex<Option<Scopes>>,
    /// With concurrent iterations none is the last one.
    pub keeps_last: bool,
    pub vault: VaultReplies,
}

impl Live {
    pub fn take_last(&self) -> Option<Scopes> {
        lock(&self.last).take()
    }

    fn learn(&self, learn: impl Fn(&mut Redactor)) {
        lock(&self.scene.hider).learn(learn);
    }

    fn note(&self, lane: Lane, line: Line) {
        lock(&self.traces).entry(lane).or_default().add(line);
    }

    fn heard(&self, lane: Lane, source: Source, result: &Delivery) {
        for hop in s1post_runner::hops(result) {
            self.learn(|redactor| {
                redactor.learn_hop(hop);
            });
        }
        let mut traces = lock(&self.traces);
        let trace = traces.entry(lane).or_default();
        if matches!(source, Source::Request | Source::Login) {
            trace.own.push(result.clone());
        }
        trace.barred.hear(source, result);
        trace.add(Line::Sent(source, result.clone()));
    }
}

impl Listener for Live {
    fn on(&self, event: &Event) {
        self.on_lane(Lane::default(), event);
    }

    fn on_lane(&self, lane: Lane, event: &Event) {
        match event {
            Event::ItemStarted { item, .. } => {
                if let Some(place) = self.places.get(&item.index) {
                    self.now.store(*place, Ordering::Relaxed);
                }
            }
            Event::Console { level, values, .. } => {
                self.note(lane, Line::Log(*level, values.clone()));
            }
            Event::Warning { text, .. } => self.note(lane, Line::Warning(text.clone())),
            Event::Query { query, .. } => {
                let level = match query.error {
                    Some(_) => LogLevel::Error,
                    None => LogLevel::Info,
                };
                self.note(lane, Line::Log(level, vec![query.to_string().into()]));
            }
            Event::Traffic { source, result, .. } => {
                if let Ok(space) = self.ctx.space() {
                    space.latest.hear(event, self.environment.as_deref());
                }
                self.heard(lane, *source, result);
            }
            Event::ItemRetried(report) => {
                let mut traces = lock(&self.traces);
                let trace = traces.entry(lane).or_default();
                trace.own.clear();
                trace.barred = Barred::default();
                trace.add(Line::Retried(report.clone()));
            }
            Event::ItemFinished(report) => {
                // A stale external store value may be the cause, so later requests fetch again.
                if let ItemOutcome::Answered(exchange) = &report.outcome
                    && matches!(exchange.response().status, 401 | 403)
                {
                    self.vault.outside.drop_stale(&self.ctx.app);
                }
                let trace = lock(&self.traces).remove(&lane);
                let Some(item) = self.places.get(&report.item.index) else {
                    return;
                };
                let done = Done {
                    scene: self.scene.clone(),
                    item: *item,
                    report: report.clone(),
                    row: self
                        .rows
                        .at(report.iteration, self.beyond)
                        .unwrap_or_default(),
                    trace: trace.unwrap_or_default(),
                };
                // The queue is bounded, so this waits on a slow disk rather than holding every
                // response in memory.
                let _ = self.out.send(Message::Done(Box::new(done)));
            }
            Event::RunStarted { .. }
            | Event::IterationStarted { .. }
            | Event::Test { .. }
            | Event::IterationFinished { .. } => {}
        }
    }

    fn reveal(&self, found: Reveal<'_>) {
        if let Reveal::Scopes(scopes) = found
            && self.keeps_last
        {
            *lock(&self.last) = Some(scopes.clone());
        }
        self.learn(|redactor| match found {
            Reveal::Scopes(scopes) => redactor.learn(scopes),
            Reveal::Variable(variable) => redactor.learn_variable(variable),
            Reveal::Login(auth) => redactor.learn_auth(auth),
            Reveal::Secret(value) => redactor.hide_encoded(value),
        });
    }
}
