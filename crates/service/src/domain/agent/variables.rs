//! Setting variables. A secret value is typed by the user, never given by the agent.

use std::collections::BTreeMap;

use apivo_agent::policy::Access;
use apivo_store::{Doc, StoreError, VariableDoc, Workspace};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    addresses::address_variables,
    moves::moves_by_values,
    outward::Outward,
    permit::{AgentAction, AgentChange, AgentWhat, question},
    run::{Reply, route},
    turn::Step,
    write::permit_change,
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
    variables: Vec<VariableDoc>,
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
        variables: variables.clone(),
    })
}

impl Held {
    fn is_secret(&self, name: &str) -> bool {
        let mut same = self.variables.iter().filter(|one| one.name == name);
        same.any(|one| one.secret)
    }

    fn has(&self, ctx: &Ctx, scope: &str, name: &str) -> Result<bool, String> {
        Ok(self.variables.iter().any(|one| one.name == name)
            || !local_value(ctx, scope, name, false)?.is_null())
    }

    /// What requests use now: this machine's value, else the shared one.
    fn value(&self, ctx: &Ctx, scope: &str, name: &str) -> Result<String, String> {
        let shared = || {
            let mut same = self.variables.iter().filter(|one| one.name == name);
            same.next().and_then(|one| one.value.clone())
        };
        let value = match local_value(ctx, scope, name, false)? {
            Value::Null => shared().unwrap_or_default(),
            local => local,
        };
        Ok(match value {
            Value::Null => String::new(),
            Value::String(text) => text,
            other => other.to_string(),
        })
    }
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
    // Everything is checked before anything is asked or written.
    let mut plain = BTreeMap::new();
    for one in &given.values {
        let secret = one.secret || held.is_secret(&one.name);
        match &one.value {
            _ if one.name.trim().is_empty() => return Err("a variable needs a name".into()),
            Some(value) if value.contains(apivo_agent::COVERED) => {
                return Err("••• only stands in for a hidden value".into());
            }
            Some(_) if secret => {
                return Err(format!(
                    "{} is secret: leave value out and the user types it in the app.",
                    one.name
                ));
            }
            Some(value) => {
                plain.insert(one.name.clone(), value.clone());
            }
            None if secret => {}
            None => return Err(format!("{} needs a value", one.name)),
        }
    }
    if !plain.is_empty() {
        permit_plain(ctx, &scope, &held, &plain).await?;
    }
    let mut told = vec![];
    for one in given.values {
        let secret = one.value.is_none();
        let value = match one.value.clone() {
            Some(value) => Some(value),
            None => typed(ctx, &one, &held.scope_name).await?,
        };
        let Some(value) = value else {
            told.push(json!({ "name": one.name, "set": false, "why": "the user declined" }));
            continue;
        };
        keep(ctx, &scope, &one.name, &value, secret).await?;
        told.push(json!({ "name": one.name, "set": true }));
    }
    Ok(Reply::Data(json!({ "variables": told })))
}

/// One question for all of them. A variable an address is written with is asked about every time.
async fn permit_plain(
    ctx: &Ctx,
    scope: &str,
    held: &Held,
    plain: &BTreeMap<String, String>,
) -> Result<(), String> {
    let addresses = address_variables(ctx).await.map_err(said)?;
    let outward = Outward::new(ctx).await.map_err(said)?;
    let mut changes = vec![];
    for (name, value) in plain {
        changes.push(AgentChange {
            name: format!("{name} in {}", held.scope_name),
            kind: None,
            what: match held.has(ctx, scope, name)? {
                true => AgentWhat::Changed,
                false => AgentWhat::Created,
            },
            before: outward.text(&held.value(ctx, scope, name)?),
            after: outward.text(value),
        });
    }
    let moves = match plain.keys().any(|name| addresses.contains(name)) {
        true => Some(moves_by_values(ctx, scope, plain.clone()).await?),
        false => None,
    };
    permit_change(ctx, moves, changes).await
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
    let doc = || {
        let scope = scope.to_owned();
        ctx.files(move |files| Ok(files.get(&scope)?.doc.clone()))
    };
    let before = doc().await.map_err(said)?;
    // Making a variable secret takes its shared value out of the file, so the file is journalled
    // too.
    let same = json!({ "before": before.as_ref(), "after": before.as_ref() });
    let file = Step::begin(ctx, "edit", scope, before.name(), &same).map_err(said)?;
    let step = Step::begin(ctx, "variable", scope, name, &detail).map_err(said)?;
    let params = json!({ "scope": scope, "name": name, "value": value, "secret": secret });
    if let Err(error) = route(ctx, "variables.keep", params).await {
        step.drop(ctx);
        file.drop(ctx);
        return Err(error);
    }
    step.done(ctx, scope, &detail).map_err(said)?;
    let after = doc().await.map_err(said)?;
    if after == before {
        file.drop(ctx);
        return Ok(());
    }
    let changed = json!({ "before": before.as_ref(), "after": after.as_ref() });
    file.done(ctx, scope, &changed).map_err(said)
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
