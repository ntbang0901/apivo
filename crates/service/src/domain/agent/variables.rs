//! Setting variables. A secret value is typed by the user, never given by the agent.

use apivo_agent::policy::{Access, Deed};
use apivo_store::{Doc, StoreError, Workspace};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    permit::{AgentAction, AgentChange, AgentWhat, permit, question},
    reach::address_variables,
    run::{Reply, route},
    turn::Step,
};
use crate::{ctx::Ctx, domain::asks::Answer};

fn said(error: crate::ApiError) -> String {
    error.message
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SetVariables {
    scope: String,
    values: Vec<SetOne>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetOne {
    name: String,
    value: Option<String>,
    #[serde(default)]
    secret: bool,
    reason: Option<String>,
}

struct Held {
    scope_name: String,
    /// Names declared secret in the file.
    secrets: Vec<String>,
}

fn held(files: &Workspace, scope: &str) -> Result<Held, StoreError> {
    let entry = files.get(scope)?;
    let variables = match entry.doc.as_ref() {
        Doc::Environment(doc) => &doc.variables,
        Doc::Collection(doc) => &doc.variables,
        _ => {
            return Err(StoreError::Refused(
                "only environments, collections and globals hold variables".into(),
            ));
        }
    };
    Ok(Held {
        scope_name: entry.doc.name().to_owned(),
        secrets: variables
            .iter()
            .filter(|one| one.secret)
            .map(|one| one.name.clone())
            .collect(),
    })
}

pub(super) async fn set_variables(ctx: &Ctx, given: SetVariables) -> Result<Reply, String> {
    let scope = match &*given.scope {
        "globals" => apivo_store::GLOBALS.to_owned(),
        other => other.to_owned(),
    };
    let wanted = scope.clone();
    let held = ctx
        .files(move |files| held(files, &wanted))
        .await
        .map_err(said)?;
    let addresses = ctx
        .files(|files| address_variables(files))
        .await
        .map_err(said)?;
    let mut told = vec![];
    for one in given.values {
        if one
            .value
            .as_deref()
            .is_some_and(|text| text.contains(apivo_agent::COVERED))
        {
            return Err("••• only stands in for a hidden value".into());
        }
        let secret = one.secret || held.secrets.contains(&one.name);
        if secret && one.value.is_some() {
            return Err(format!(
                "{} is secret: leave value out and the user types it in the app.",
                one.name
            ));
        }
        let value = match &one.value {
            Some(value) => {
                let changes = vec![AgentChange {
                    name: format!("{} in {}", one.name, held.scope_name),
                    kind: None,
                    what: AgentWhat::Changed,
                    before: String::new(),
                    after: value.clone(),
                }];
                // A variable an address is written with is asked about every time.
                let is_address = addresses.contains(&one.name);
                let (deed, key) = match is_address {
                    true => (Deed::Sensitive, "sensitive"),
                    false => (Deed::Change, "change"),
                };
                permit(ctx, deed, key, || match is_address {
                    true => AgentAction::Sensitive { changes },
                    false => AgentAction::Change { changes },
                })
                .await?;
                value.clone()
            }
            None if secret => match typed(ctx, &one, &held.scope_name).await? {
                Some(value) => value,
                None => {
                    told.push(
                        json!({ "name": one.name, "set": false, "why": "the user declined" }),
                    );
                    continue;
                }
            },
            None => return Err(format!("{} needs a value", one.name)),
        };
        keep(ctx, &scope, &one.name, &value, secret).await?;
        told.push(json!({ "name": one.name, "set": true }));
    }
    Ok(Reply::Data(json!({ "variables": told })))
}

/// The user types the secret; the agent never sees it.
async fn typed(ctx: &Ctx, one: &SetOne, scope: &str) -> Result<Option<String>, String> {
    // Read only agents may not even ask.
    let seat = ctx.agent.as_ref().ok_or("no agent")?;
    if seat.access == Access::Read {
        return Err("Not allowed: you are connected read only.".into());
    }
    let action = AgentAction::Secret {
        name: one.name.clone(),
        scope: scope.to_owned(),
        reason: one.reason.clone().unwrap_or_default(),
    };
    match question(ctx, action, false, true).await? {
        Answer::Filled(mut given) => Ok(given.remove("value").filter(|text| !text.is_empty())),
        _ => Ok(None),
    }
}

async fn keep(ctx: &Ctx, scope: &str, name: &str, value: &str, secret: bool) -> Result<(), String> {
    let old = local_value(ctx, scope, name, secret)?;
    let detail = json!({ "scope": scope, "secret": secret, "before": old, "after": value });
    let step = Step::begin(ctx, "variable", scope, name, &detail).map_err(said)?;
    let params = json!({ "scope": scope, "name": name, "value": value, "secret": secret });
    match route(ctx, "variables.keep", params).await {
        Ok(_) => step.done(ctx, scope, &detail).map_err(said),
        Err(error) => {
            step.drop(ctx);
            Err(error)
        }
    }
}

/// This machine's own value, `null` when there is none.
pub(super) fn local_value(
    ctx: &Ctx,
    scope: &str,
    name: &str,
    secret: bool,
) -> Result<Value, String> {
    let workspace = ctx.space().map_err(said)?.id.clone();
    if secret {
        let value = ctx.secret(scope, name).map_err(said)?;
        return Ok(value.map_or(Value::Null, Value::String));
    }
    let mut all = ctx
        .db()
        .local_values(&workspace, scope)
        .map_err(|error| error.to_string())?;
    Ok(all.remove(name).flatten().unwrap_or(Value::Null))
}
