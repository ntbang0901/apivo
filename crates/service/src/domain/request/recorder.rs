use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use s1post_core::{Scopes, Variable, value_to_text};
use s1post_runner::{
    Delivery, Event, Follower, ItemInfo, ItemOutcome, ItemReport, Listener, Redactor, Reveal,
    TestReport,
};
use s1post_script::TestStatus;
use s1post_store::new_id;
use serde_json::Value;

use super::{
    failure::{Barred, Failure},
    owner::{self, Owners},
    plan::Plan,
    report::{HopView, ScriptProblem, SendReport, SendState, TestView, VisualizerView},
    stream::Live,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::console::{ConsoleBody, KEEP, Level, TrafficSource},
    space::lock,
};

const TOO_MANY_SECRETS: &str = "A body holds too many tokens, so the app only remembers the first 10,000. \
     Scripts that print the rest will not have them masked.";

/// Listens to one send: pushes each console line at once and keeps the final result.
pub(crate) struct Recorder {
    ctx: Ctx,
    /// Empty for previews, which write nothing to the console.
    send: Option<String>,
    /// Learns during the run, since scripts and servers may produce new secrets, such as a fresh
    /// token.
    redactor: Mutex<Redactor>,
    /// Only vault values. Others the user can click to reveal, while vault values never leave Rust.
    vaulted: Mutex<Redactor>,
    /// Like `vaulted`, plus variables the user marked secret. For display pages: they have no
    /// reveal button and can be saved to a file.
    veiled: Mutex<Redactor>,
    /// A new secret was learnt since lines were last rechecked.
    learned: AtomicBool,
    owners: Owners,
    target: String,
    environment: Option<String>,
    last: Mutex<Option<Arc<ItemReport>>>,
    barred: Mutex<Barred>,
    /// Exchanges of the request itself.
    own: Mutex<Vec<Delivery>>,
    /// Console lines written, with their events, to mask again when more secrets are learnt.
    written: Mutex<VecDeque<(u64, Event)>>,
    /// Where the response appears progressively, when someone is watching.
    live: Option<Arc<Live>>,
}

impl Recorder {
    pub fn new(ctx: Ctx, send: Option<String>, plan: &Plan) -> Self {
        Self {
            ctx,
            send,
            redactor: Mutex::new(plan.redactor()),
            vaulted: Mutex::default(),
            veiled: Mutex::new(declared(&plan.scopes())),
            learned: AtomicBool::default(),
            owners: Owners::of(&plan.collection, &plan.target),
            target: plan.target.clone(),
            environment: plan.chosen.clone(),
            last: Mutex::default(),
            barred: Mutex::default(),
            own: Mutex::default(),
            written: Mutex::default(),
            live: None,
        }
    }

    pub fn following(mut self, live: Arc<Live>) -> Self {
        self.live = Some(live);
        self
    }

    /// Also masks vault values used by earlier sends of the same connection.
    pub fn seeded(self, vaulted: Redactor) -> Self {
        Self {
            vaulted: Mutex::new(vaulted),
            ..self
        }
    }

    /// The request's own result, not script requests.
    pub fn answer(&self) -> Option<Arc<ItemReport>> {
        lock(&self.last).clone()
    }

    pub fn rehearsed(&self) -> Result<Arc<ItemReport>, ApiError> {
        self.answer()
            .ok_or_else(|| ApiError::internal("could not preview the request"))
    }

    pub fn vaulted(&self) -> Redactor {
        lock(&self.vaulted).clone()
    }

    /// Also knows secrets a script just received or computed.
    pub fn redactor(&self) -> Redactor {
        lock(&self.redactor).clone()
    }

    pub fn finish(&self, at: i64) -> SendReport {
        let id = new_id();
        let redactor = self.redactor();
        let vaulted = self.vaulted();
        let hops = lock(&self.own)
            .iter()
            .flat_map(|result| hops(result, &redactor))
            .collect();
        let report = match self.answer() {
            Some(item) => SendReport::of(id, at, &item, hops, &self.owners, &redactor),
            None => SendReport {
                id,
                at,
                hops,
                state: SendState::Cancelled,
                ..SendReport::default()
            },
        };
        let mut report = report.without(&vaulted);
        report.visualizer = report.visualizer.map(|view| self.veil(view));
        report.bar(&lock(&self.barred));
        report
    }

    pub fn veil(&self, view: VisualizerView) -> VisualizerView {
        view.without(&lock(&self.veiled))
    }

    /// A request a script calls lives elsewhere in the collection.
    fn owners(&self, item: &ItemInfo) -> Owners {
        if item.id == self.target {
            self.owners.clone()
        } else {
            Owners::only(&item.name, &item.id)
        }
    }

    /// Turns an event into console lines, masked with the known secrets.
    fn lines(&self, event: &Event) -> Vec<ConsoleBody> {
        let redactor = &*lock(&self.redactor);
        let vaulted = match self.ctx.app.vault().is_shown_in_console() {
            true => Redactor::off(),
            false => self.vaulted(),
        };
        match event {
            Event::Console { level, values, .. } => vec![ConsoleBody::Log {
                level: Level::from(*level),
                masked: hide(values, redactor),
                values: values
                    .iter()
                    .map(|value| vaulted.known_value(value.clone()))
                    .collect(),
            }],
            Event::Warning { text, .. } => vec![ConsoleBody::Warning {
                text: redactor.text(text).into_owned(),
            }],
            Event::Query { query, .. } => vec![ConsoleBody::Query {
                dataset: query.dataset.clone(),
                source: query.source.clone(),
                sql: redactor.text(&query.sql).into_owned(),
                rows: query
                    .rows
                    .map(|rows| u32::try_from(rows).unwrap_or(u32::MAX)),
                elapsed: u32::try_from(query.elapsed.as_millis()).unwrap_or(u32::MAX),
                error: query
                    .error
                    .as_ref()
                    .map(|error| redactor.text(error).into_owned()),
            }],
            Event::Traffic { source, result, .. } => vec![ConsoleBody::Traffic {
                source: TrafficSource::from(*source),
                hops: hops(result, redactor)
                    .into_iter()
                    .map(|hop| hop.without(&vaulted))
                    .collect(),
                error: result
                    .as_ref()
                    .err()
                    .map(|error| Failure::of(error, redactor)),
            }],
            Event::ItemFinished(report) => {
                let owners = self.owners(&report.item);
                let problem = |failure| ScriptProblem::of(failure, &owners, redactor);
                let failures = report.script_errors.iter();
                let mut lines: Vec<_> = failures
                    .map(|failure| ConsoleBody::ScriptError {
                        problem: problem(failure),
                    })
                    .collect();
                if let ItemOutcome::NotSent(reason) = &report.outcome {
                    let text = format!("Could not send: {}", redactor.text(reason));
                    lines.push(ConsoleBody::Warning { text });
                }
                lines
            }
            Event::Test {
                item,
                phase,
                result,
            } => {
                let TestStatus::Failed(error) = &result.status else {
                    return vec![];
                };
                let report = TestReport {
                    phase: *phase,
                    owner: owner::blamed(error).unwrap_or_else(|| item.name.clone()),
                    result: result.clone(),
                };
                let test = TestView::of(&report, &self.owners(item), redactor);
                vec![ConsoleBody::TestFailed { test }]
            }
            Event::RunStarted { .. }
            | Event::IterationStarted { .. }
            | Event::ItemStarted { .. }
            | Event::ItemRetried(_)
            | Event::IterationFinished { .. } => vec![],
        }
    }

    /// `shown` holds the values about to be learnt. If masking leaves it unchanged, written lines
    /// are unchanged too.
    fn learn(&self, shown: &str, learn: impl FnOnce(&mut Redactor)) {
        let mut redactor = lock(&self.redactor);
        let before = redactor.text(shown).into_owned();
        learn(&mut redactor);
        if redactor.text(shown) != before {
            self.learned.store(true, Ordering::Relaxed);
        }
    }

    /// Returns `false` when there are too many secrets to remember all.
    fn learn_traffic(&self, result: &Delivery) -> bool {
        let mut redactor = lock(&self.redactor);
        let mut all = true;
        for hop in s1post_runner::hops(result) {
            all &= redactor.learn_hop(hop);
        }
        self.learned.store(true, Ordering::Relaxed);
        all
    }

    /// A script may set a new secret after printing or sending it, so old lines must be masked
    /// again.
    fn hide_again(&self) {
        if !self.learned.swap(false, Ordering::Relaxed) {
            return;
        }
        let written = lock(&self.written);
        let again = |(id, event): &(u64, Event)| Some((*id, self.lines(event).pop()?));
        let bodies = written.iter().filter_map(again).collect();
        self.ctx.app.console().rewrite(&self.ctx, bodies);
    }
}

impl Listener for Recorder {
    fn follower(&self) -> Option<Arc<dyn Follower>> {
        let live = self.live.clone()?;
        live.veil(self.redactor(), self.vaulted());
        Some(live)
    }

    fn reveal(&self, found: Reveal<'_>) {
        match found {
            Reveal::Scopes(scopes) => {
                hide_declared(&mut lock(&self.veiled), scopes);
                self.learn(&texts(scopes), |redactor| redactor.learn(scopes));
                self.hide_again();
            }
            Reveal::Variable(variable) => {
                if is_declared(variable) {
                    lock(&self.veiled).learn_variable(variable);
                }
                self.learn(&value_to_text(&variable.value), |redactor| {
                    redactor.learn_variable(variable);
                });
            }
            Reveal::Login(auth) => {
                let values = auth.params.values().map(value_to_text);
                let values = values.collect::<Vec<_>>().join("\n");
                self.learn(&values, |redactor| redactor.learn_auth(auth));
            }
            Reveal::Secret(value) => {
                lock(&self.vaulted).hide_encoded(value);
                lock(&self.veiled).hide_encoded(value);
                self.learn(value, |redactor| redactor.hide_encoded(value));
                self.hide_again();
            }
        }
    }

    fn on(&self, event: &Event) {
        let mut knows_all = true;
        if let Ok(space) = self.ctx.space() {
            space.latest.hear(event, self.environment.as_deref());
        }
        if let Event::Traffic { source, result, .. } = event {
            knows_all = self.learn_traffic(result);
            lock(&self.barred).hear(*source, result);
            if TrafficSource::from(*source).is_own() {
                lock(&self.own).push(result.clone());
            }
        }
        if let Event::ItemFinished(report) = event {
            self.hide_again();
            *lock(&self.last) = Some(report.clone());
        }
        let Some(send) = &self.send else {
            return;
        };
        let item = match event {
            Event::Console { item, .. }
            | Event::Traffic { item, .. }
            | Event::Test { item, .. }
            | Event::Query { item, .. } => Some(&**item),
            Event::Warning { item, .. } => item.as_deref(),
            Event::ItemFinished(report) => Some(&*report.item),
            _ => None,
        };
        let console = self.ctx.app.console();
        for body in self.lines(event) {
            let id = console.write(&self.ctx, send, item, body);
            // When a request ends all its secrets are known, so no more remasking.
            if !matches!(event, Event::ItemFinished(_)) {
                let mut written = lock(&self.written);
                written.extend(id.map(|id| (id, event.clone())));
                if written.len() > KEEP {
                    written.pop_front();
                }
            }
        }
        if !knows_all {
            let text = TOO_MANY_SECRETS.to_owned();
            console.write(&self.ctx, send, item, ConsoleBody::Warning { text });
        }
    }
}

fn hops(result: &Delivery, redactor: &Redactor) -> Vec<HopView> {
    let hops = s1post_runner::hops(result).into_iter();
    hops.map(|hop| HopView::of(hop, redactor)).collect()
}

fn hide(values: &[Value], redactor: &Redactor) -> Option<Vec<Value>> {
    let masked: Vec<Value> = values
        .iter()
        .cloned()
        .map(|value| redactor.value(value))
        .collect();
    (masked != values).then_some(masked)
}

/// Every variable's value, one per line.
fn texts(scopes: &Scopes) -> String {
    let lines: Vec<String> = variables(scopes)
        .map(|variable| value_to_text(&variable.value))
        .collect();
    lines.join("\n")
}

fn variables(scopes: &Scopes) -> impl Iterator<Item = &Variable> {
    let Scopes {
        local,
        data,
        environment,
        collection,
        globals,
    } = scopes;
    let all = [local, data, environment, collection, globals];
    all.into_iter().flat_map(|scope| &scope.values)
}

fn is_declared(variable: &Variable) -> bool {
    variable.kind.as_deref() == Some("secret")
}

fn hide_declared(redactor: &mut Redactor, scopes: &Scopes) {
    for variable in variables(scopes).filter(|variable| is_declared(variable)) {
        redactor.learn_variable(variable);
    }
}

fn declared(scopes: &Scopes) -> Redactor {
    let mut redactor = Redactor::new();
    hide_declared(&mut redactor, scopes);
    redactor
}
