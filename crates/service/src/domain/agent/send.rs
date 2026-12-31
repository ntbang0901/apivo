//! Sending one request: build it without sending, ask what the permissions say, then send it the
//! way the app does.

use std::{collections::BTreeMap, sync::Arc};

use apivo_agent::{
    patch::{self, Operation},
    policy::{Deed, is_safe},
};
use apivo_core::{Part, Request, Variable};
use apivo_runner::ItemOutcome;
use apivo_store::{Doc, RequestDoc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    Allowance,
    addresses::variables_in,
    look::active_environment,
    outward::Outward,
    permit::{AgentAction, AgentPair, permit},
    reach::{Secrets, known_origins, known_pairs, record_pair},
    results::{HEAD, Stored, body_of, stored_send, summary},
    run::{Reply, route},
    turn::Step,
    write::reroutes,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        request::{
            Compose, Place, keep_scripts, plan::Plan, rehearse, report::SendReport, retest,
            send_composed,
        },
        vault::QuietVault,
    },
    space::lock,
};

fn said(error: ApiError) -> String {
    error.message
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SendOne {
    id: String,
    environment: Option<String>,
    #[serde(default)]
    variables: BTreeMap<String, String>,
    #[serde(default)]
    patch: Vec<Operation>,
    #[serde(default)]
    preview: bool,
    /// A result to run the scripts on again instead of sending.
    rerun: Option<String>,
}

/// The saved request with this send's changes.
pub(super) async fn composed(
    ctx: &Ctx,
    id: &str,
    environment: Option<String>,
    patch: &[Operation],
) -> Result<Compose, String> {
    let wanted = id.to_owned();
    let doc = ctx
        .files(move |files| Ok(files.get(&wanted)?.doc.clone()))
        .await
        .map_err(said)?;
    let Doc::Request(request) = doc.as_ref() else {
        return Err(format!(
            "\"{}\" is not an HTTP request, so it cannot be sent from here",
            doc.name()
        ));
    };
    let request: RequestDoc = match patch.is_empty() {
        true => request.as_ref().clone(),
        false => {
            if patch::writes_cover(patch) {
                return Err("••• only stands in for a hidden value".into());
            }
            let before = serde_json::to_value(request).map_err(|error| error.to_string())?;
            let after = patch::apply(&before, patch)?;
            if reroutes(&before, &after) || before["link"] != after["link"] {
                return Err("a patch for one send cannot change the link, the proxy or certificate checks; edit asks the user about those".into());
            }
            serde_json::from_value(after)
                .map_err(|error| format!("the patched request is not valid: {error}"))?
        }
    };
    let environment = match environment {
        Some(id) => Some(id),
        None => active_environment(ctx).await?,
    };
    Ok(Compose {
        doc: request,
        place: Place {
            item: Some(id.to_owned()),
            environment,
            ..Place::default()
        },
    })
}

pub(super) fn override_variables(plan: &mut Plan, values: &BTreeMap<String, String>) {
    for (name, value) in values {
        plan.environment.values.retain(|one| one.key != *name);
        plan.environment
            .values
            .push(Variable::new(name, value.as_str()));
    }
}

/// The request as it would go out, without running scripts or touching the network, and the secrets
/// it carries.
pub(super) async fn built(
    ctx: &Ctx,
    compose: &Compose,
    values: &BTreeMap<String, String>,
) -> Result<(Request, Vec<String>, String), String> {
    let mut plan = Plan::new(ctx, compose).await.map_err(said)?;
    override_variables(&mut plan, values);
    keep_scripts(&mut plan.collection, |_| false);
    let vault = Arc::new(QuietVault(ctx.clone()));
    let recorder = rehearse(ctx, &plan, Some(vault)).await.map_err(said)?;
    let item = recorder.rehearsed().map_err(said)?;
    let ItemOutcome::Preview { request, .. } = &item.outcome else {
        return Err(item
            .error()
            .unwrap_or_else(|| "the request cannot be built".into()));
    };
    let secrets = Secrets::new(ctx, &plan.scopes(), &plan.collection).map_err(said)?;
    let carried = secrets.carried(request);
    Ok((request.as_ref().clone(), carried, plan.name.clone()))
}

/// Refuses what the workspace file does not allow at all.
pub(super) fn within_ceiling(ctx: &Ctx, request: &Request) -> Result<(), String> {
    let ceiling = &ctx.agent.as_ref().ok_or("no agent")?.ceiling;
    let host = &request.url.host;
    if !ceiling.lets_host(host) {
        return Err(format!(
            "Not allowed: the workspace file does not let agents call {host}."
        ));
    }
    if !ceiling.lets_method(&request.method) {
        return Err(format!(
            "Not allowed: the workspace file does not let agents send {}.",
            request.method
        ));
    }
    Ok(())
}

/// The secrets going somewhere they never went.
pub(super) fn new_pairs(
    ctx: &Ctx,
    origin: &str,
    carried: &[String],
) -> Result<Vec<AgentPair>, String> {
    let pairs = known_pairs(ctx).map_err(said)?;
    Ok(carried
        .iter()
        .filter(|name| !pairs.contains(&((*name).clone(), origin.to_owned())))
        .map(|name| AgentPair {
            secret: name.clone(),
            origin: origin.to_owned(),
        })
        .collect())
}

/// What the user agreed to is remembered.
pub(super) fn record_consent(ctx: &Ctx, origin: &str, pairs: &[AgentPair]) -> Result<(), String> {
    record_pair(ctx, "", origin).map_err(said)?;
    for pair in pairs {
        record_pair(ctx, &pair.secret, &pair.origin).map_err(said)?;
    }
    Ok(())
}

fn body_text(request: &Request) -> String {
    let parts = request.body.parts();
    let text: Vec<String> = parts
        .iter()
        .map(|part| match part {
            Part::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            Part::File { .. } => "(a file)".to_owned(),
        })
        .collect();
    text.concat()
}

pub(super) async fn send_request(ctx: &Ctx, given: SendOne) -> Result<Reply, String> {
    if let Some(result) = &given.rerun {
        return rerun(ctx, &given, result).await;
    }
    let compose = composed(ctx, &given.id, given.environment, &given.patch).await?;
    let routed = variables_in(ctx, &["/settings/proxy"]).await;
    let routed = routed.map_err(said)?;
    if let Some(name) = given.variables.keys().find(|name| routed.contains(*name)) {
        return Err(format!(
            "{name} decides which proxy requests go through, so it cannot be given for one send"
        ));
    }
    let (request, carried, name) = built(ctx, &compose, &given.variables).await?;
    let outward = Outward::new(ctx).await.map_err(said)?;
    let url = outward.server(&request.url.to_string());
    if given.preview {
        let headers: Vec<Value> = request
            .headers
            .iter()
            .map(|header| {
                json!({ "name": header.name, "value": outward.header(&header.name, &header.value) })
            })
            .collect();
        return Ok(Reply::Data(json!({
            "nothingSent": true,
            "method": request.method,
            "url": url,
            "headers": headers,
            "body": outward.server(&body_text(&request)),
        })));
    }
    within_ceiling(ctx, &request)?;
    let allowance = ctx.agent.as_ref().and_then(|seat| seat.allowance.clone());
    if let Some(allowance) = &allowance {
        allowance.lets_method(&request.method)?;
        allowance.fits(1)?;
    }
    let origin = request.url.origin();
    let known = known_origins(ctx).map_err(said)?.contains(&origin);
    let pairs = new_pairs(ctx, &origin, &carried)?;
    let safe = is_safe(&request.method);
    let deed = match pairs.is_empty() {
        true => Deed::Send { safe, known },
        false => Deed::NewPair,
    };
    let environment = compose.place.environment.clone();
    let environment_name = ctx
        .files(move |files| {
            let entry = environment.and_then(|id| files.get(&id).ok());
            Ok(entry.map(|entry| entry.doc.name().to_owned()))
        })
        .await
        .map_err(said)?;
    let asked = pairs.clone();
    let key = format!("send {} {origin}", request.method);
    permit(ctx, deed, &key, || AgentAction::Send {
        request: name.clone(),
        method: request.method.clone(),
        url: url.clone(),
        environment: environment_name,
        secrets: carried.clone(),
        new_pairs: asked,
    })
    .await?;
    record_consent(ctx, &origin, &pairs)?;
    if let Some(seat) = &ctx.agent {
        seat.approve(&request.method, &origin);
    }

    // Counted here as well as looked at above, for calls arriving together.
    if let Some(allowance) = &allowance {
        allowance.take(1)?;
    }
    let detail = json!({ "method": request.method, "url": url });
    let step = Step::begin(ctx, "send", &given.id, &name, &detail).map_err(said)?;
    let send = format!("agent-{}", apivo_store::new_id());
    let report = send_composed(ctx.clone(), &send, compose, &given.variables).await;
    let report = match report {
        Ok(report) => report,
        Err(error) => {
            step.drop(ctx);
            return Err(error.message);
        }
    };
    let mut detail = detail;
    detail["status"] = json!(report.response.as_ref().map(|response| response.status));
    step.done(ctx, &given.id, &detail).map_err(said)?;
    answer(ctx, &given.id, &send, format!("res:{send}"), report).await
}

/// Runs the post-response scripts of the saved request on a response already received. Nothing is
/// sent, also not by the scripts.
async fn rerun(ctx: &Ctx, given: &SendOne, result: &str) -> Result<Reply, String> {
    let stored = stored_send(ctx, result).await?;
    let environment = given.environment.clone();
    let compose = composed(ctx, &given.id, environment, &given.patch).await?;
    let seat = ctx.agent.as_ref().ok_or("no agent")?;
    let mut quiet = seat.renamed(&seat.by.name, seat.turn);
    quiet.allowance = Some(Arc::new(Allowance::nothing()));
    let mut sealed = ctx.clone();
    sealed.agent = Some(Arc::new(quiet));
    let report = retest(sealed, compose, stored.report).await.map_err(said)?;
    let send = report.id.clone();
    answer(
        ctx,
        &given.id,
        &send,
        format!("res:agent-{}", apivo_store::new_id()),
        report,
    )
    .await
}

/// Console lines of one send, as text.
async fn console(ctx: &Ctx, send: &str) -> Vec<String> {
    let lines = ctx.app.console_lines(send);
    lines
        .iter()
        .filter_map(|line| serde_json::to_string(line).ok())
        .collect()
}

async fn answer(
    ctx: &Ctx,
    item: &str,
    send: &str,
    id: String,
    report: SendReport,
) -> Result<Reply, String> {
    let workspace = ctx.space().map_err(said)?.id.clone();
    let stored = Stored {
        workspace,
        item: Some(item.to_owned()),
        console: console(ctx, send).await,
        report: report.clone(),
    };
    lock(&ctx.app.agents().results).put(id.clone(), stored);
    let outward = Outward::new(ctx).await.map_err(said)?;
    let mut told = summary(&outward, &report);
    told["id"] = json!(id);
    Ok(match body_of(ctx, &report) {
        Ok(body) => {
            let body = outward.server(&body);
            let start: String = body.chars().take(HEAD).collect();
            told["bodyCut"] = json!(start.len() < body.len());
            Reply::Fenced(told, start)
        }
        Err(_) => Reply::Data(told),
    })
}

/// Waits for a run, stopping it when the agent gives up.
pub(super) struct StopOnDrop {
    pub ctx: Ctx,
    pub run: i64,
    pub armed: bool,
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let (ctx, run) = (self.ctx.clone(), self.run);
        tokio::spawn(async move {
            let _ = route(&ctx, "run.stop", json!({ "run": run })).await;
        });
    }
}
