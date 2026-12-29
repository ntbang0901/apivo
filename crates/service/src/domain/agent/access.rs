//! What the user has allowed agents here: connections, approved addresses and reviewed scripts.

use std::collections::BTreeMap;

use apivo_agent::policy::Access;
use apivo_local::script_hash;
use apivo_store::{StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::scripts::sources_in;
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
    space::lock,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("agent.connections", connections),
        Route::new("agent.setAccess", set_access),
        Route::new("agent.revoke", revoke),
        Route::new("agent.reaches", reaches),
        Route::new("agent.removeReach", remove_reach),
        Route::new("agent.scripts", scripts),
        Route::new("agent.review", review),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct AgentConnectionView {
    workspace: String,
    /// `null` when the app no longer knows that workspace.
    workspace_name: Option<String>,
    name: String,
    program: String,
    /// `read`, `ask` or `edit`.
    access: String,
    at: i64,
}

async fn connections(ctx: Ctx, _: Nothing) -> Result<Vec<AgentConnectionView>, ApiError> {
    let known = ctx.db().workspaces()?;
    Ok(ctx
        .db()
        .agent_connections()?
        .into_iter()
        .map(|one| AgentConnectionView {
            workspace_name: known
                .iter()
                .find(|row| row.id == one.workspace)
                .map(|row| row.name.clone()),
            workspace: one.workspace,
            name: one.name,
            program: one.program,
            access: one.access,
            at: one.at,
        })
        .collect())
}

#[derive(Deserialize, TS)]
struct ConnectionId {
    workspace: String,
    name: String,
}

#[derive(Deserialize, TS)]
struct SetAccess {
    workspace: String,
    name: String,
    access: String,
}

async fn set_access(ctx: Ctx, params: SetAccess) -> Result<(), ApiError> {
    let access =
        Access::read(&params.access).ok_or_else(|| ApiError::invalid("unknown access level"))?;
    let known = ctx
        .db()
        .agent_connection(&params.workspace, &params.name)?
        .ok_or_else(|| ApiError::not_found("this connection was already removed"))?;
    ctx.db().set_agent_connection(
        &params.workspace,
        &params.name,
        &known.program,
        access.name(),
    )?;
    // A narrower level takes back what was allowed for the running turn too.
    lock(&ctx.app.agents().granted).clear();
    ctx.app.emit(None, AppEvent::AgentChanged);
    Ok(())
}

async fn revoke(ctx: Ctx, params: ConnectionId) -> Result<(), ApiError> {
    ctx.db()
        .remove_agent_connection(&params.workspace, &params.name)?;
    lock(&ctx.app.agents().granted).clear();
    ctx.app.stop_agents(Some(&params.workspace), None);
    ctx.app.emit(None, AppEvent::AgentChanged);
    Ok(())
}

#[derive(Serialize, TS)]
struct AgentReachView {
    /// Empty means the address alone.
    secret: String,
    origin: String,
    at: i64,
}

async fn reaches(ctx: Ctx, _: Nothing) -> Result<Vec<AgentReachView>, ApiError> {
    let found = ctx.db().agent_reaches(&ctx.space()?.id)?;
    Ok(found
        .into_iter()
        .filter(|one| !one.origin.is_empty())
        .map(|one| AgentReachView {
            secret: one.secret,
            origin: one.origin,
            at: one.at,
        })
        .collect())
}

#[derive(Deserialize, TS)]
struct ReachId {
    secret: String,
    origin: String,
}

async fn remove_reach(ctx: Ctx, params: ReachId) -> Result<(), ApiError> {
    let workspace = &ctx.space()?.id;
    ctx.db()
        .remove_agent_reach(workspace, &params.secret, &params.origin)?;
    ctx.emit(AppEvent::AgentChanged);
    Ok(())
}

/// A script an agent wrote: sealed until reviewed, or approved since.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct AgentScriptView {
    /// Sent back to `agent.review`.
    hash: String,
    /// The request, folder or collection holding it.
    item: String,
    name: String,
    source: String,
    approved: bool,
    /// The folders and collection above, so a request can tell which scripts run with it.
    above: Vec<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Where each of these scripts is written; `true` marks the approved ones.
fn written(
    files: &Workspace,
    listed: &BTreeMap<Vec<u8>, bool>,
) -> Result<Vec<AgentScriptView>, StoreError> {
    let mut found = BTreeMap::new();
    for entry in files.entries() {
        let tree = apivo_store::Tree {
            id: entry.id.clone(),
            doc: entry.doc.clone(),
            children: vec![],
        };
        for source in sources_in(&apivo_store::collection_to_model(&tree)) {
            let hash = script_hash(&source);
            if let Some(&approved) = listed.get(&hash) {
                let line = files.lineage(&entry.id);
                found.insert(
                    (entry.id.clone(), hex(&hash)),
                    AgentScriptView {
                        hash: hex(&hash),
                        item: entry.id.clone(),
                        name: entry.doc.name().to_owned(),
                        source,
                        approved,
                        above: line.iter().skip(1).map(|one| one.id.clone()).collect(),
                    },
                );
            }
        }
    }
    Ok(found.into_values().collect())
}

async fn scripts(ctx: Ctx, _: Nothing) -> Result<Vec<AgentScriptView>, ApiError> {
    // Scripts recorded when the user sent them carry no item: those were never an agent's.
    let listed: BTreeMap<Vec<u8>, bool> = ctx
        .db()
        .agent_scripts(&ctx.space()?.id)?
        .into_iter()
        .filter(|one| !one.item.is_empty())
        .map(|one| (one.hash, one.reviewed))
        .collect();
    if listed.is_empty() {
        return Ok(vec![]);
    }
    ctx.files(move |files| written(files, &listed)).await
}

#[derive(Deserialize, TS)]
struct ScriptId {
    hash: String,
    /// `false` seals an approved script again.
    approved: bool,
}

async fn review(ctx: Ctx, params: ScriptId) -> Result<(), ApiError> {
    let workspace = &ctx.space()?.id;
    let known = ctx.db().agent_scripts(workspace)?;
    let found = known
        .iter()
        .find(|one| hex(&one.hash) == params.hash)
        .ok_or_else(|| ApiError::not_found("this script changed; open it again"))?;
    ctx.db()
        .review_agent_script(workspace, &found.hash, params.approved)?;
    // Until now it stayed on this machine.
    ctx.app.sync().changed(workspace);
    ctx.emit(AppEvent::AgentChanged);
    Ok(())
}
