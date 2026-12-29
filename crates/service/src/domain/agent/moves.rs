//! Where requests would go after a change of address, and which secrets would go along: what the
//! user needs to see before saying yes.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use apivo_store::{Doc, GLOBALS, Kind, StoreError, Workspace};
use serde_json::Value;

use super::{
    addresses::Values,
    look::active_environment,
    permit::AgentMove,
    send::built,
    write::{Planned, changed_variables},
};
use crate::{
    ctx::Ctx,
    domain::request::{Compose, Place},
};

/// Requests looked at for one change. More say the same thing again.
const LOOKED: usize = 20;

type NewValues = BTreeMap<String, String>;

/// One request before and after, with the variables that change.
struct Trial {
    before: Compose,
    after: Compose,
    values: NewValues,
}

pub(super) async fn moves_of(ctx: &Ctx, plans: &[Planned]) -> Result<Vec<AgentMove>, String> {
    let active = active_environment(ctx).await?;
    let mut trials = vec![];
    for one in plans {
        if let (Doc::Request(before), Doc::Request(after)) = (&one.before, &one.after) {
            let compose = |doc| Compose {
                doc,
                place: place(&one.id, active.clone()),
            };
            trials.push(Trial {
                before: compose(before.as_ref().clone()),
                after: compose(after.as_ref().clone()),
                values: NewValues::new(),
            });
            continue;
        }
        let value = |doc: &Doc| serde_json::to_value(doc).map_err(|error| error.to_string());
        let after = value(&one.after)?;
        let names = changed_variables(&value(&one.before)?, &after);
        let rows = after["variables"].as_array().into_iter().flatten();
        let values = rows
            .filter_map(|row| Some((row["name"].as_str()?, row["value"].as_str()?)))
            .filter(|(name, _)| names.iter().any(|one| one == name))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        trials.extend(using(ctx, &one.id, values, active.clone()).await?);
    }
    Ok(compared(ctx, trials).await)
}

/// The same for variables about to be set in `scope`.
pub(super) async fn moves_by_values(
    ctx: &Ctx,
    scope: &str,
    values: NewValues,
) -> Result<Vec<AgentMove>, String> {
    let active = active_environment(ctx).await?;
    let trials = using(ctx, scope, values, active).await?;
    Ok(compared(ctx, trials).await)
}

fn place(id: &str, environment: Option<String>) -> Place {
    Place {
        item: Some(id.to_owned()),
        environment,
        ..Place::default()
    }
}

/// Requests whose address is written with one of these variables.
async fn using(
    ctx: &Ctx,
    scope: &str,
    values: NewValues,
    active: Option<String>,
) -> Result<Vec<Trial>, String> {
    let (wanted, names) = (scope.to_owned(), values.keys().cloned().collect());
    let written = Values::read(ctx).await.map_err(|error| error.message)?;
    let found = ctx
        .files(move |files| addressed_with(files, &wanted, &names, &written))
        .await
        .map_err(|error| error.message)?;
    let (is_environment, requests) = found;
    let environment = match is_environment {
        true => Some(scope.to_owned()),
        false => active,
    };
    let trial = |(id, doc): (String, Doc)| {
        let Doc::Request(doc) = doc else { return None };
        let compose = || Compose {
            doc: doc.as_ref().clone(),
            place: place(&id, environment.clone()),
        };
        Some(Trial {
            before: compose(),
            after: compose(),
            values: values.clone(),
        })
    };
    Ok(requests.into_iter().filter_map(trial).collect())
}

fn addressed_with(
    files: &Workspace,
    scope: &str,
    names: &HashSet<String>,
    written: &Values,
) -> Result<(bool, Vec<(String, Doc)>), StoreError> {
    let is_environment = files.get(scope)?.kind == Kind::Environment && scope != GLOBALS;
    let is_everywhere = files.get(scope)?.kind == Kind::Environment;
    let requests = files.entries().filter(|entry| {
        entry.kind == Kind::Request
            && (is_everywhere || files.lineage(&entry.id).iter().any(|one| one.id == scope))
    });
    let mut found = vec![];
    for entry in requests {
        let url = serde_json::to_value(entry.doc.as_ref())
            .map(|doc| doc["url"].clone())
            .unwrap_or(Value::Null);
        if !written.names_behind(&url).is_disjoint(names) {
            found.push((entry.id.clone(), entry.doc.as_ref().clone()));
        }
        if found.len() == LOOKED {
            break;
        }
    }
    Ok((is_environment, found))
}

async fn compared(ctx: &Ctx, trials: Vec<Trial>) -> Vec<AgentMove> {
    let mut found: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for one in trials.into_iter().take(LOOKED) {
        // One that cannot be built goes nowhere yet; sending it asks then.
        let Ok((after, secrets, _)) = built(ctx, &one.after, &one.values).await else {
            continue;
        };
        let before = built(ctx, &one.before, &NewValues::new()).await;
        let from = before.map_or(String::new(), |(request, ..)| request.url.origin());
        let to = after.url.origin();
        if from != to {
            found.entry((from, to)).or_default().extend(secrets);
        }
    }
    found
        .into_iter()
        .map(|((from, to), secrets)| AgentMove {
            from,
            to,
            secrets: secrets.into_iter().collect(),
        })
        .collect()
}
