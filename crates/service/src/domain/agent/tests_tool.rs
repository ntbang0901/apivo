//! Running a folder or collection: one question for the whole run, then the app's own runner.

use std::{
    collections::{BTreeMap, HashSet},
    time::Duration,
};

use apivo_agent::policy::{Deed, is_safe};
use apivo_store::{Kind, StoreError, Workspace};
use serde::Deserialize;
use serde_json::json;

use super::{
    outward::Outward,
    permit::{AgentAction, AgentPair, AgentRunLine, permit},
    reach::known_origins,
    results::read_result,
    run::{Reply, args, route},
    send::{StopOnDrop, built, composed, new_pairs, record_consent, within_ceiling},
    turn::Step,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::run::start::{StartRun, launch},
};

/// Lines of the question; the rest are counted.
const SHOWN: usize = 50;
const MOST: usize = 500;

fn said(error: ApiError) -> String {
    error.message
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RunTests {
    items: Vec<String>,
    environment: Option<String>,
    iterations: Option<u32>,
    only: Option<Vec<String>>,
    #[serde(default)]
    stop_on_failure: bool,
}

fn requests_under(files: &Workspace, ids: &[String]) -> Result<Vec<String>, StoreError> {
    let mut found = vec![];
    let mut seen = HashSet::new();
    for id in ids {
        files.tree(id)?.visit(&mut |one| {
            if one.doc.kind() == Kind::Request && seen.insert(one.id.clone()) {
                found.push(one.id.clone());
            }
        });
    }
    Ok(found)
}

pub(super) async fn run_tests(ctx: &Ctx, given: RunTests) -> Result<Reply, String> {
    let targets = given.only.clone().unwrap_or(given.items.clone());
    let wanted = targets.clone();
    let ids = ctx
        .files(move |files| requests_under(files, &wanted))
        .await
        .map_err(said)?;
    if ids.is_empty() {
        return Err("there are no HTTP requests there".into());
    }
    if ids.len() > MOST {
        return Err(format!("run at most {MOST} requests at once"));
    }
    let outward = Outward::new(ctx).await.map_err(said)?;
    let known = known_origins(ctx).map_err(said)?;
    let mut lines = vec![];
    let mut pairs: Vec<AgentPair> = vec![];
    let mut origins = BTreeMap::new();
    let (mut changing, mut strange) = (0, false);
    let mut environment = given.environment.clone();
    for id in &ids {
        let compose = composed(ctx, id, environment.clone(), &[]).await?;
        environment.clone_from(&compose.place.environment);
        let (request, carried, name) = built(ctx, &compose, &BTreeMap::new()).await?;
        within_ceiling(ctx, &request).map_err(|reason| format!("\"{name}\": {reason}"))?;
        let origin = request.url.origin();
        changing += u32::from(!is_safe(&request.method));
        strange |= !known.contains(&origin);
        for pair in new_pairs(ctx, &origin, &carried)? {
            if !pairs.contains(&pair) {
                pairs.push(pair);
            }
        }
        origins.insert(origin, ());
        lines.push(AgentRunLine {
            name,
            method: request.method.clone(),
            url: outward.server(&request.url.to_string()),
        });
    }
    let total = ids.len() as u32;
    let deed = match pairs.is_empty() {
        false => Deed::NewPair,
        true => Deed::Send {
            safe: changing == 0,
            known: !strange,
        },
    };
    let asked = pairs.clone();
    let key = format!("run {}", targets.join(" "));
    permit(ctx, deed, &key, || AgentAction::Run {
        total,
        changing,
        requests: lines.into_iter().take(SHOWN).collect(),
        new_pairs: asked,
    })
    .await?;
    for origin in origins.keys() {
        let here: Vec<AgentPair> = pairs
            .iter()
            .filter(|pair| pair.origin == *origin)
            .cloned()
            .collect();
        record_consent(ctx, origin, &here)?;
    }

    let mut config = json!({
        "stop": if given.stop_on_failure { "onFailure" } else { "never" },
    });
    if let Some(iterations) = given.iterations {
        config["iterations"] = json!(iterations.clamp(1, 1000));
    }
    // Only the HTTP requests asked about: other kinds do not pass the doorkeeper.
    let params = json!({ "targets": ids, "config": config, "environment": environment });
    let name = format!("{total} requests");
    let step =
        Step::begin(ctx, "send", &targets[0], &name, &json!({ "run": true })).map_err(said)?;
    let params: StartRun = serde_json::from_value(params).map_err(|error| error.to_string())?;
    let started = launch(ctx.clone(), params, None).await;
    let (entry, mut finished) = match started {
        Ok(started) => started,
        Err(error) => {
            step.drop(ctx);
            return Err(error.message);
        }
    };
    let run = entry.id;
    step.done(ctx, &targets[0], &json!({ "run": run }))
        .map_err(said)?;
    let mut stop = StopOnDrop {
        ctx: ctx.clone(),
        run,
        armed: true,
    };
    // No event subscription: that would look like a window able to answer questions.
    let progress = ctx.agent.as_ref().and_then(|seat| seat.progress.clone());
    loop {
        tokio::select! {
            _ = &mut finished => break,
            () = tokio::time::sleep(Duration::from_secs(1)), if progress.is_some() => {
                let opened = route(ctx, "run.open", json!({ "run": run })).await?;
                let counts = &opened["entry"]["counts"];
                if let Some(progress) = &progress {
                    let line = format!("{} of {} done", counts["done"], counts["planned"]);
                    let _ = progress.send(line);
                }
            }
        }
    }
    stop.armed = false;
    let asked = json!({ "id": format!("run:{run}") });
    let asked = args(asked.as_object().cloned().unwrap_or_default())?;
    read_result(ctx, asked).await
}
