//! Sends a request being composed, saved or not.

mod along;
pub(crate) mod certificate;
mod embedded;
pub(crate) mod failure;
pub(crate) mod latest;
pub(crate) mod owner;
pub(crate) mod plan;
pub(crate) mod questions;
pub(crate) mod quiet;
pub(crate) mod recorder;
pub(crate) mod report;
mod retest;
mod shadowed;
pub(crate) mod stream;

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use apivo_core::{Request, Scopes, Variable};
use apivo_dataset::ids;
use apivo_local::now;
use apivo_model::{Collection, Event, Node, RequestDef, Settings};
use apivo_runner::{ItemOutcome, Limits, RunOptions, RunOutcome, Selection, Vault};
use apivo_shared::values::Values;
use apivo_socket::Handshake;
use apivo_store::{Doc, RequestDoc, new_id, settings_to_model};
use serde::{Deserialize, Deserializer, de::Error};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{
    ApiError, AppEvent, ErrorCode,
    ctx::Ctx,
    domain::{
        agent,
        asks::Replies,
        cookies::{self, RunCookieGate},
        dataset::{dataset_names, script_datasets},
        history,
        vault::{self, QuietVault, RunVault},
    },
    network,
    route::Route,
    settings::AppSettings,
    values::Layer,
};
pub use failure::Failure;
pub(crate) use latest::Everywhere;
use plan::Plan;
use recorder::Recorder;
use report::{Pair, PreviewHeader, PreviewView, SendReport, SendState};
pub(crate) use retest::retest;
use stream::Live;

pub(crate) fn routes() -> Vec<Route> {
    let own = vec![
        Route::new("request.send", send),
        Route::new("request.cancel", cancel),
        Route::new("request.preview", preview),
        Route::new("request.questions", questions::questions),
        Route::new("request.sentAlong", along::sent_along),
    ];
    own.into_iter()
        .chain(embedded::routes())
        .chain(retest::routes())
        .chain(stream::routes())
        .collect()
}

/// Where the composed item takes variables, auth and scripts.
#[derive(Clone, Default, Deserialize, TS)]
#[ts(optional_fields)]
pub(crate) struct Place {
    /// A saved item whose document is being edited.
    pub item: Option<String>,
    /// Folder or collection holding the unsaved item.
    pub parent: Option<String>,
    pub environment: Option<String>,
    /// Draft ID of an unsaved item, so history knows which sends share a tab.
    pub draft: Option<String>,
    /// Trial values for undeclared variables. For this send only; not saved.
    pub trials: Option<HashMap<String, String>>,
    /// Answers for `{{?One-time code}}` variables. Not saved.
    pub answers: Option<HashMap<String, String>>,
}

/// The HTTP request being composed.
#[derive(Clone, Default, Deserialize, TS)]
pub(crate) struct Compose {
    pub doc: RequestDoc,
    #[serde(flatten)]
    pub place: Place,
}

/// An item being composed, of any type, for work done before sending or connecting.
#[derive(Deserialize, TS)]
pub(crate) struct Outgoing {
    #[serde(deserialize_with = "request_unless_said")]
    pub doc: Doc,
    #[serde(flatten)]
    pub place: Place,
}

/// A document with no type is an HTTP request.
fn request_unless_said<'de, D: Deserializer<'de>>(from: D) -> Result<Doc, D::Error> {
    let mut doc = Map::deserialize(from)?;
    doc.entry("kind").or_insert_with(|| "request".into());
    Doc::deserialize(Value::Object(doc)).map_err(D::Error::custom)
}

#[derive(Deserialize, TS)]
struct SendParams {
    /// A name the UI gives, to cancel this send.
    send: String,
    request: Compose,
}

async fn send(ctx: Ctx, params: SendParams) -> Result<SendReport, ApiError> {
    send_composed(ctx, &params.send, params.request, &BTreeMap::new()).await
}

/// Sends a composed request. `values` override variables for this send only.
pub(crate) async fn send_composed(
    ctx: Ctx,
    send_name: &str,
    compose: Compose,
    values: &BTreeMap<String, String>,
) -> Result<SendReport, ApiError> {
    let space = ctx.space()?.clone();
    let mut plan = Plan::new(&ctx, &compose).await?;
    for (name, value) in values {
        plan.environment.values.retain(|one| one.key != *name);
        let value = Variable::new(name, value.as_str());
        plan.environment.values.push(value);
    }
    let at = now();
    let runner = match space.runner(&ctx.app) {
        Ok(runner) => runner,
        Err(error) if error.code == ErrorCode::Refused => {
            return Ok(SendReport {
                id: new_id(),
                at,
                state: SendState::NotSent,
                error: Some(Failure::certificate_file(error.message)),
                ..SendReport::default()
            });
        }
        Err(error) => return Err(error),
    };
    let send = Some(send_name.to_owned());
    let scripts = &compose.doc.scripts;
    if let Some(id) = &compose.place.item {
        agent::follow_draft(&ctx, id, Doc::Request(Box::new(compose.doc.clone()))).await?;
    }
    // Trusting an edited script is for the user's own edits only.
    if ctx.agent.is_none() {
        vault::follow_edit(&ctx, &plan.owner.id, plan.saved_scripts.as_ref(), scripts)?;
        cookies::follow_edit(&ctx, &plan.owner.id, plan.saved_scripts.as_ref(), scripts)?;
    }
    let live = Arc::new(Live::new(new_id(), send_name.to_owned()));
    let recorder = Arc::new(Recorder::new(ctx.clone(), send, &plan).following(live.clone()));
    let replies = Replies::of_send(send_name);
    replies.overheard.join(recorder.clone());
    let options = plan.options_among(&ctx, &replies);
    let target = plan.target.clone();
    let sent = |id: &str| id == target;
    agent::record_user_send(&ctx, &plan.collection, &plan.scopes(), &sent);
    let stop = space.begin(send_name);
    let arriving = ctx.app.responses().begin(live.clone());
    let mut running = std::pin::pin!(runner.run(&plan.collection, options, recorder.clone()));
    let mut tick = tokio::time::interval(stream::EVERY);
    let outcome = loop {
        tokio::select! {
            outcome = &mut running => break Some(outcome),
            () = stop.notified() => break None,
            _ = tick.tick() => ctx.report_incoming(&live),
        }
    };
    space.finish(send_name);
    let (arrivals, cut) = live.end();
    let mut report = recorder.finish(at);
    report.id.clone_from(&live.id);
    if let Some(response) = &mut report.response {
        response.cut = cut;
    }
    match outcome {
        Some(outcome) => plan.absorb(&ctx, &outcome?)?,
        None => report.state = SendState::Cancelled,
    }
    if let Some(item) = recorder.answer() {
        ctx.app.responses().add(&report.id, &item, &arrivals);
    }
    drop(arriving);
    report.arrivals = arrivals;
    agent::record_reached(&ctx, report.hops.iter().map(|hop| hop.url.as_str()));
    if recorder.answer().is_some() {
        space.save_cookies(&ctx.app)?;
    }
    history::remember(&ctx, &compose, &plan, &mut report, &recorder).await?;
    // Only for this send; not recorded in history.
    let refused = report.response.as_ref();
    if refused.is_some_and(|response| matches!(response.status, 401 | 403)) {
        report.stale = replies.vault.outside.drop_stale(&ctx.app);
    }
    Ok(report)
}

impl Plan {
    pub(crate) fn limits(&self, settings: &AppSettings) -> Limits {
        let mut limits = network::limits(settings);
        if let Some(own) = self.timeout {
            limits.request = own;
        }
        limits
    }

    pub(crate) fn options(&self, ctx: &Ctx) -> RunOptions {
        self.options_among(ctx, &Replies::default())
    }

    /// `replies` is what the user already answered elsewhere in the same send or run.
    pub(crate) fn options_among(&self, ctx: &Ctx, replies: &Replies) -> RunOptions {
        let settings = ctx.settings();
        let answers = self.answers.clone();
        let everywhere = Everywhere::new(ctx, self.chosen.clone(), answers, replies.clone());
        let vault = RunVault::new(ctx, self.owner.clone(), &self.collection);
        let vault = vault.sharing(replies.clone());
        let gate = RunCookieGate::new(ctx, self.owner.clone(), &self.collection, replies.clone());
        RunOptions {
            environment: self.environment.clone(),
            globals: self.globals.clone(),
            selection: Selection::Only(vec![self.target.clone()]),
            limits: self.limits(&settings),
            settings: defaults(&settings),
            answers: self.answers.clone(),
            saved_requests: Some(Arc::new(everywhere)),
            vault: Some(Arc::new(vault)),
            cookie_gate: Some(Arc::new(gate)),
            datasets: script_datasets(ctx),
            names: Arc::new(ids(dataset_names(ctx))),
            seal: agent::seal_for(ctx, &self.collection, &self.scopes(), Some(&self.target)),
            ..RunOptions::default()
        }
    }

    /// Scripts may have changed variables; keep them for next time.
    pub(crate) fn absorb(&self, ctx: &Ctx, outcome: &RunOutcome) -> Result<(), ApiError> {
        keep_variables(ctx, &self.scopes(), &outcome.scopes)
    }
}

/// Keeps what scripts changed in variables. `before` is the initial variables, with every scope ID.
pub(crate) fn keep_variables(ctx: &Ctx, before: &Scopes, after: &Scopes) -> Result<(), ApiError> {
    let values = Values {
        db: ctx.db(),
        workspace: &ctx.space()?.id,
    };
    let changed = values.keep(before, after)?;
    if !changed.is_empty() {
        ctx.emit(AppEvent::ValuesChanged { scopes: changed });
    }
    Ok(())
}

/// The app's default sending options, as the engine reads them.
pub(crate) fn defaults(settings: &AppSettings) -> Settings {
    let mut send = settings.send.clone();
    if !settings.send_no_cache {
        send.hidden_headers.push("cache-control".into());
    }
    settings_to_model(&send)
}

#[derive(Deserialize, TS)]
struct CancelSend {
    send: String,
}

/// `false` when that send had already finished.
async fn cancel(ctx: Ctx, params: CancelSend) -> Result<bool, ApiError> {
    Ok(ctx.space()?.cancel(&params.send))
}

/// The request that would be sent, after substitution and generated headers. Runs no script and
/// uses no network.
async fn preview(ctx: Ctx, params: Outgoing) -> Result<PreviewView, ApiError> {
    let headers = params.doc.common().map(|common| common.headers.to_vec());
    let headers = headers.unwrap_or_default();
    let is_socket = matches!(params.doc, Doc::WebSocket(_));
    let shadowed = shadowed::shadowed(&ctx, &params.doc, &params.place).await;
    let mut plan = Plan::of(&ctx, params.doc, &params.place).await?;
    without_scripts(&mut plan.collection);
    let vault = Arc::new(QuietVault(ctx.clone()));
    let recorder = rehearse(&ctx, &plan, Some(vault)).await?;
    let item = recorder.rehearsed()?;
    let redactor = recorder.redactor();
    let vaulted = recorder.vaulted();
    let hidden = |text: &String| redactor.text(text).into_owned();
    let warnings = item.warnings.iter().map(hidden).collect();
    let typed = |name: &str| {
        let mut rows = headers.iter().filter(|row| row.enabled);
        rows.any(|row| row.name.trim().eq_ignore_ascii_case(name))
    };
    Ok(match &item.outcome {
        ItemOutcome::Preview {
            request, unsigned, ..
        } => {
            let mut shown: Vec<PreviewHeader> = Pair::sent(&request.headers, &redactor)
                .into_iter()
                .map(|pair| {
                    let pair = pair.without(&vaulted);
                    let is_typed = typed(&pair.name);
                    let replaces = is_typed && is_replaced(&pair.name, unsigned, request);
                    PreviewHeader {
                        replaces,
                        ..PreviewHeader::new(pair, !is_typed || replaces)
                    }
                })
                .collect();
            if is_socket {
                add_handshake(&mut shown);
            }
            PreviewView {
                method: request.method.clone(),
                // This address shows right under the Params table, so secret variables are masked
                // too.
                url: redactor
                    .known(&vaulted.known(&request.url.to_string()))
                    .into_owned(),
                headers: shown,
                shadowed,
                body: report::BodyPreview::of(&request.body, report::PREVIEW).without(&vaulted),
                warnings,
                error: None,
            }
        }
        _ => PreviewView {
            error: item.error().map(|error| hidden(&error)),
            warnings,
            ..PreviewView::default()
        },
    })
}

/// A typed header `name` goes on the wire with another value, for example overridden by the
/// Authorization section.
fn is_replaced(name: &str, typed: &RequestDef, sent: &Request) -> bool {
    let named = |other: &str| other.trim().eq_ignore_ascii_case(name);
    let typed: Vec<&str> = typed
        .headers
        .iter()
        .filter(|header| !header.disabled && named(&header.key))
        .map(|header| header.value.as_deref().unwrap_or_default().trim())
        .collect();
    let mut sent = sent.headers.iter().filter(|header| named(&header.name));
    !typed.is_empty() && !sent.any(|header| typed.contains(&header.value.trim()))
}

/// Headers the app sets itself when opening a WebSocket, replacing same-named typed rows.
fn add_handshake(headers: &mut Vec<PreviewHeader>) {
    for (name, value) in Handshake::new(vec![]).headers() {
        headers.retain(|header| !header.name.eq_ignore_ascii_case(&name));
        let value = match name.as_str() {
            "Sec-WebSocket-Key" => "(random on each connection)".into(),
            _ => value,
        };
        let pair = Pair {
            name,
            value,
            secret: false,
        };
        headers.push(PreviewHeader::new(pair, true));
    }
}

/// Builds and signs the request of `plan` without sending. Its scripts, if any, still run. Without
/// the vault `{{vault:name}}` is a variable like any other.
pub(crate) async fn rehearse(
    ctx: &Ctx,
    plan: &Plan,
    vault: Option<Arc<dyn Vault>>,
) -> Result<Arc<Recorder>, ApiError> {
    let recorder = Arc::new(Recorder::new(ctx.clone(), None, plan));
    let options = RunOptions {
        preview: true,
        vault,
        ..plan.options(ctx)
    };
    let runner = ctx.space()?.runner(&ctx.app)?;
    runner
        .run(&plan.collection, options, recorder.clone())
        .await?;
    Ok(recorder)
}

pub(crate) fn without_scripts(collection: &mut Collection) {
    keep_scripts(collection, |_| false);
}

/// Drops scripts `keep` rejects, at every level.
pub(crate) fn keep_scripts(collection: &mut Collection, keep: impl Fn(&Event) -> bool) {
    fn walk(nodes: &mut [Node], keep: &impl Fn(&Event) -> bool) {
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    folder.events.retain(keep);
                    walk(&mut folder.nodes, keep);
                }
                Node::Item(item) => item.events.retain(keep),
            }
        }
    }
    collection.events.retain(&keep);
    walk(&mut collection.nodes, &keep);
}

/// The variable layers a request uses.
pub(crate) struct Layers {
    pub environments: Vec<Layer>,
    pub collection: Option<Layer>,
    pub globals: Layer,
}
