//! Writing changed items: ask what the permissions say, journal, then save all or none.

use apivo_agent::policy::Deed;
use apivo_local::ChangeKind;
use apivo_runner::Redactor;
use apivo_store::{Doc, Save, StoreError};
use serde_json::{Value, json};

use super::{
    addresses::address_variables,
    moves::moves_of,
    outward::Outward,
    permit::{AgentAction, AgentChange, AgentMove, AgentWhat, permit},
    scripts::{Changed, note_agent_scripts},
    turn::Step,
};
use crate::{ApiError, ctx::Ctx, domain::snippet::is_sensitive as signs_in};

/// Settings that decide which way requests travel. `other` holds settings under the names of the
/// collection format, certificate checks included.
const ROUTES: [&str; 6] = [
    "/settings/proxy",
    "/settings/verifyTls",
    "/settings/keepAuthorization",
    "/settings/disabledTls",
    "/settings/ciphers",
    "/settings/other",
];

fn said(error: ApiError) -> String {
    error.message
}

/// Item content as the user reads it in a question, typed secrets covered.
fn shown(outward: &Outward, doc: Option<&Doc>) -> Result<String, String> {
    let Some(doc) = doc else {
        return Ok(String::new());
    };
    let (yaml, _) = crate::domain::compare::shown(doc, false).map_err(said)?;
    Ok(outward.text(&yaml))
}

pub(super) fn change_of(
    outward: &Outward,
    what: AgentWhat,
    before: Option<&Doc>,
    after: Option<&Doc>,
) -> Result<AgentChange, String> {
    // Renamed, it is still known to the user by the name it has now.
    let doc = before.or(after);
    Ok(AgentChange {
        name: doc.map(|doc| doc.name().to_owned()).unwrap_or_default(),
        kind: doc.map(Doc::kind),
        what,
        before: shown(outward, before)?,
        after: shown(outward, after)?,
    })
}

/// Headers a request signs in with.
fn logins(doc: &Value) -> Vec<&Value> {
    let rules = Redactor::new();
    let rows = doc["headers"].as_array().into_iter().flatten();
    rows.filter(|row| signs_in(&rules, row["name"].as_str().unwrap_or_default()))
        .collect()
}

/// Whether requests would travel another way: a proxy, or a weaker check of certificates.
pub(super) fn reroutes(before: &Value, after: &Value) -> bool {
    differs(&ROUTES, before, after)
}

/// The settings of this item that reroute, `null` when it has none.
pub(super) fn routes_of(doc: &Doc) -> Value {
    let doc = serde_json::to_value(doc).unwrap_or_default();
    let found = ROUTES
        .iter()
        .filter_map(|place| Some((*place, doc.pointer(place)?)));
    let found: serde_json::Map<String, Value> = found
        .map(|(place, value)| (place.to_owned(), value.clone()))
        .collect();
    match found.is_empty() {
        true => Value::Null,
        false => Value::Object(found),
    }
}

fn differs(places: &[&str], before: &Value, after: &Value) -> bool {
    let is_moved = |place: &&str| before.pointer(place) != after.pointer(place);
    places.iter().any(is_moved)
}

fn is_sensitive(before: &Value, after: &Value) -> bool {
    differs(&["/url", "/auth"], before, after)
        || reroutes(before, after)
        || logins(before) != logins(after)
}

/// Names whose rows differ between the two versions.
pub(super) fn changed_variables(before: &Value, after: &Value) -> Vec<String> {
    let rows = |doc: &Value| doc["variables"].as_array().cloned().unwrap_or_default();
    let (before, after) = (rows(before), rows(after));
    let differs = |from: &[Value], other: &[Value]| -> Vec<String> {
        from.iter()
            .filter(|row| !other.contains(row))
            .filter_map(|row| row["name"].as_str().map(str::to_owned))
            .collect()
    };
    [differs(&before, &after), differs(&after, &before)].concat()
}

/// One item about to change.
pub(super) struct Planned {
    pub id: String,
    pub before: Doc,
    pub after: Doc,
    /// The version the change was made from.
    pub revision: String,
}

/// Where requests would go instead, when the changes touch an address, the authorization or the way
/// requests travel, which is asked about every time.
pub(super) async fn sensitive_moves(
    ctx: &Ctx,
    plans: &[Planned],
) -> Result<Option<Vec<AgentMove>>, String> {
    let addresses = address_variables(ctx).await.map_err(said)?;
    let mut sensitive = false;
    for one in plans {
        let value = |doc: &Doc| serde_json::to_value(doc).map_err(|error| error.to_string());
        let (before, after) = (value(&one.before)?, value(&one.after)?);
        sensitive |= is_sensitive(&before, &after)
            || changed_variables(&before, &after)
                .iter()
                .any(|name| addresses.contains(name));
    }
    Ok(match sensitive {
        true => Some(moves_of(ctx, plans).await?),
        false => None,
    })
}

/// Asks, then writes all changes or none. Gives the new revisions.
pub(super) async fn write(ctx: &Ctx, plans: &[Planned]) -> Result<Vec<String>, String> {
    let moves = sensitive_moves(ctx, plans).await?;
    let outward = Outward::new(ctx).await.map_err(said)?;
    let changes = plans
        .iter()
        .map(|one| {
            let (before, after) = (Some(&one.before), Some(&one.after));
            change_of(&outward, AgentWhat::Changed, before, after)
        })
        .collect::<Result<Vec<_>, _>>()?;
    permit_change(ctx, moves, changes).await?;
    save(ctx, plans).await
}

/// `moves` is given for a sensitive change, which is asked about every time, whatever was allowed
/// for the turn.
pub(super) async fn permit_change(
    ctx: &Ctx,
    moves: Option<Vec<AgentMove>>,
    changes: Vec<AgentChange>,
) -> Result<(), String> {
    let (deed, key, action) = match moves {
        Some(moves) => (
            Deed::Sensitive,
            "sensitive",
            AgentAction::Sensitive { changes, moves },
        ),
        None => (Deed::Change, "change", AgentAction::Change { changes }),
    };
    permit(ctx, deed, key, || action).await
}

async fn save(ctx: &Ctx, plans: &[Planned]) -> Result<Vec<String>, String> {
    let mut steps = vec![];
    for one in plans {
        // Before writing: a script in a file and not yet noted would run as the user's own.
        let changed = Changed {
            id: &one.id,
            old: Some(&one.before),
            new: &one.after,
        };
        note_agent_scripts(ctx, &changed).map_err(said)?;
        let detail = json!({ "before": one.before, "after": one.after });
        let step = Step::begin(ctx, "edit", &one.id, one.after.name(), &detail);
        steps.push(step.map_err(said)?);
    }
    let saves: Vec<Save> = plans
        .iter()
        .map(|one| Save {
            id: one.id.clone(),
            doc: one.after.clone(),
            expected: Some(one.revision.clone()),
        })
        .collect();
    let ids: Vec<String> = plans.iter().map(|one| one.id.clone()).collect();
    let written = ctx
        .files_as(Some(ChangeKind::Agent), move |files| {
            files.reload()?;
            let revisions = files.save_all(saves)?;
            let docs = ids.iter().map(|id| Ok(files.get(id)?.doc.clone()));
            let docs = docs.collect::<Result<Vec<_>, StoreError>>()?;
            Ok((revisions, docs))
        })
        .await;
    let (revisions, docs) = match written {
        Ok(written) => written,
        Err(error) => {
            steps.into_iter().for_each(|step| step.drop(ctx));
            return Err(error.message);
        }
    };
    for ((step, one), doc) in steps.into_iter().zip(plans).zip(&docs) {
        let detail = json!({ "before": one.before, "after": doc.as_ref() });
        step.done(ctx, &one.id, &detail).map_err(said)?;
    }
    Ok(revisions)
}
