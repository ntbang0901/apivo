//! What the app's own screens ask about agents: activity, connections, approved addresses and
//! scripts.

use std::{collections::BTreeMap, sync::Arc};

use apivo_agent::policy::Access;
use apivo_local::{AgentStep, script_hash};
use apivo_store::{Doc, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    Seat,
    scripts::sources_in,
    undo::{UndoReport, resolve, state_parts, undo_turn},
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::command_line,
    route::{Nothing, Route},
    space::lock,
};

const TURNS: u32 = 100;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("agent.status", status),
        Route::new("agent.activity", activity),
        Route::new("agent.change", change),
        Route::new("agent.undo", undo),
        Route::new("agent.resolve", resolve_one),
        Route::new("agent.stop", stop),
        Route::new("agent.connections", connections),
        Route::new("agent.setAccess", set_access),
        Route::new("agent.revoke", revoke),
        Route::new("agent.reaches", reaches),
        Route::new("agent.removeReach", remove_reach),
        Route::new("agent.scripts", scripts),
        Route::new("agent.review", review),
        Route::new("agent.touched", touched),
        Route::new("agent.seen", seen),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct AgentStatus {
    /// `false` on systems where `apivo mcp` cannot reach the app.
    supported: bool,
    /// How to start the server from a terminal: `apivo` when that command is installed, else the
    /// program's full path. `None` when this build ships no command.
    program: Option<String>,
    /// The short command is not installed yet but can be.
    can_install: bool,
}

async fn status(ctx: Ctx, _: Nothing) -> Result<AgentStatus, ApiError> {
    let installed = command_line::is_installed(ctx.clone()).await?;
    Ok(AgentStatus {
        supported: cfg!(unix),
        program: match installed {
            Some(true) => Some("apivo".into()),
            _ => ctx
                .app
                .program()
                .map(|program| program.display().to_string()),
        },
        can_install: installed == Some(false),
    })
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct AgentStepView {
    #[ts(type = "number")]
    id: i64,
    /// `edit`, `create`, `delete`, `move`, `variable`, `setting` or `send`.
    kind: String,
    item: String,
    name: String,
    /// `false` while it runs, or when the app closed before it ended.
    done: bool,
    /// `''`, `undone`, `kept` or `conflict`.
    state: String,
    /// The parts waiting for a choice.
    parts: Vec<String>,
    method: Option<String>,
    url: Option<String>,
    status: Option<u16>,
}

fn step_view(step: AgentStep) -> AgentStepView {
    let detail: Value = serde_json::from_str(&step.detail).unwrap_or_default();
    let text = |name: &str| detail[name].as_str().map(str::to_owned);
    let parts = state_parts(&step.state);
    AgentStepView {
        id: step.id,
        done: step.done,
        state: match parts {
            Some(_) => "conflict".into(),
            None => step.state,
        },
        parts: parts.unwrap_or_default(),
        method: text("method"),
        url: text("url"),
        status: detail["status"]
            .as_u64()
            .and_then(|code| code.try_into().ok()),
        kind: step.kind,
        item: step.item,
        name: step.name,
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct AgentTurnView {
    #[ts(type = "number")]
    id: i64,
    by: String,
    program: String,
    started_at: i64,
    last_at: i64,
    undone: bool,
    steps: Vec<AgentStepView>,
}

/// A call running now.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentWorking {
    pub(super) session: String,
    pub(super) by: String,
    pub(super) tool: String,
    /// The item it works on, by name. Empty when the call names none.
    pub(super) about: String,
    pub(super) item: Option<String>,
    pub(super) waiting: bool,
}

#[derive(Serialize, TS)]
struct AgentActivity {
    turns: Vec<AgentTurnView>,
    working: Vec<AgentWorking>,
}

async fn activity(ctx: Ctx, _: Nothing) -> Result<AgentActivity, ApiError> {
    let workspace = ctx.space()?.id.clone();
    let working = ctx.app.working_agents(&workspace);
    let turns = ctx
        .blocking(move |ctx| {
            let key = ctx.app.key()?;
            let turns = ctx.db().agent_turns(&workspace, TURNS)?;
            let mut found = vec![];
            for turn in turns {
                let steps = ctx.db().agent_steps(key, turn.id)?;
                // It only read.
                if !steps.is_empty() {
                    found.push(AgentTurnView {
                        id: turn.id,
                        by: turn.by,
                        program: turn.program,
                        started_at: turn.started_at,
                        last_at: turn.last_at,
                        undone: turn.undone_at.is_some(),
                        steps: steps.into_iter().map(step_view).collect(),
                    });
                }
            }
            Ok(found)
        })
        .await?;
    Ok(AgentActivity { turns, working })
}

#[derive(Deserialize, TS)]
struct StepId {
    #[ts(type = "number")]
    turn: i64,
    #[ts(type = "number")]
    step: i64,
}

/// One change, before and after, as YAML with typed secrets covered.
#[derive(Serialize, TS)]
struct AgentDiff {
    before: String,
    after: String,
}

fn shown(value: &Value) -> Result<String, ApiError> {
    match serde_json::from_value::<Doc>(value.clone()) {
        Ok(doc) => Ok(crate::domain::compare::shown(&doc, false)?.0),
        // Variables and settings are plain values; a secret one is never shown.
        Err(_) => Ok(match value {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        }),
    }
}

async fn change(ctx: Ctx, params: StepId) -> Result<AgentDiff, ApiError> {
    ctx.blocking(move |ctx| {
        let workspace = ctx.space()?.id.clone();
        ctx.db()
            .agent_turn(&workspace, params.turn)?
            .ok_or_else(|| ApiError::not_found("this turn is no longer in the journal"))?;
        let steps = ctx.db().agent_steps(ctx.app.key()?, params.turn)?;
        let step = steps
            .into_iter()
            .find(|step| step.id == params.step)
            .ok_or_else(|| ApiError::not_found("this change is no longer in the journal"))?;
        let (before, after) = step_diff(&step)?;
        Ok(AgentDiff { before, after })
    })
    .await
}

/// What a step changed, before and after, with typed secrets covered.
pub(super) fn step_diff(step: &AgentStep) -> Result<(String, String), ApiError> {
    let detail: Value = serde_json::from_str(&step.detail)?;
    if detail["secret"] == true {
        return Ok((String::new(), apivo_agent::COVERED.into()));
    }
    let (before, after) = match &*step.kind {
        "create" => (Value::Null, detail["docs"][0]["doc"].clone()),
        "delete" => (detail["tree"]["doc"].clone(), Value::Null),
        _ => (detail["before"].clone(), detail["after"].clone()),
    };
    Ok((shown(&before)?, shown(&after)?))
}

#[derive(Deserialize, TS)]
struct TurnId {
    #[ts(type = "number")]
    turn: i64,
}

/// The panel's Undo: the user needs no permission.
fn as_person(mut ctx: Ctx) -> Ctx {
    ctx.agent = Some(Arc::new(Seat::person("Undo", 0)));
    ctx
}

async fn undo(ctx: Ctx, params: TurnId) -> Result<UndoReport, ApiError> {
    let ctx = as_person(ctx);
    undo_turn(&ctx, params.turn)
        .await
        .map_err(ApiError::refused)
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct Resolve {
    #[ts(type = "number")]
    turn: i64,
    #[ts(type = "number")]
    step: i64,
    /// Take the value from before the agent, over what the user wrote since.
    go_back: bool,
}

async fn resolve_one(ctx: Ctx, params: Resolve) -> Result<(), ApiError> {
    let ctx = as_person(ctx);
    resolve(&ctx, params.turn, params.step, params.go_back)
        .await
        .map_err(ApiError::refused)?;
    ctx.emit(AppEvent::AgentChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct StopAgents {
    /// Empty stops every agent working here.
    session: Option<String>,
}

async fn stop(ctx: Ctx, params: StopAgents) -> Result<(), ApiError> {
    let workspace = ctx.space()?.id.clone();
    ctx.app
        .stop_agents(Some(&workspace), params.session.as_deref());
    ctx.emit(AppEvent::AgentChanged);
    Ok(())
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
    ctx.emit(AppEvent::AgentChanged);
    Ok(())
}

async fn touched(ctx: Ctx, _: Nothing) -> Result<Vec<String>, ApiError> {
    let workspace = &ctx.space()?.id;
    let all = lock(&ctx.app.agents().touched);
    let mine = all.get(workspace).into_iter().flatten();
    Ok(mine.cloned().collect())
}

#[derive(Deserialize, TS)]
struct SeenItem {
    id: String,
}

async fn seen(ctx: Ctx, params: SeenItem) -> Result<(), ApiError> {
    let workspace = &ctx.space()?.id;
    let removed = lock(&ctx.app.agents().touched)
        .get_mut(workspace)
        .is_some_and(|ids| ids.remove(&params.id));
    if removed {
        ctx.emit(AppEvent::AgentChanged);
    }
    Ok(())
}
