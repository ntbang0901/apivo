//! Taking a whole turn back, newest change first, keeping what the user edited since. The undo is a
//! turn of its own, so undoing it redoes.

mod edits;
mod items;
mod marks;
mod resolve;
mod values;

use std::sync::Arc;

use apivo_agent::policy::Deed;
use apivo_local::AgentStep;
use apivo_store::Doc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    Seat,
    panel::step_diff,
    permit::{AgentAction, AgentChange, AgentWhat, permit},
    run::Reply,
};
use crate::{ApiError, AppEvent, ctx::Ctx};
use edits::undo_edits;
use items::{undo_create, undo_delete, undo_move};
use marks::{marked, unmark};
pub(super) use resolve::resolve;
use values::{undo_setting, undo_variable};

/// Something both the agent and the user changed, waiting for the user to choose.
const CONFLICT: &str = "conflict";
/// Left as it is: it is gone, or the user chose to keep it.
const KEPT: &str = "kept";
const UNDONE: &str = "undone";

#[derive(Clone, Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UndoReport {
    pub undone: u32,
    pub needs_choice: Vec<AgentConflict>,
    /// What cannot be taken back because it is no longer there.
    pub kept: Vec<String>,
    /// Requests already sent, which cannot be taken back.
    pub sent: Vec<String>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentConflict {
    /// ID of the journal line, to resolve it.
    #[ts(type = "number")]
    pub step: i64,
    pub name: String,
    /// The parts both changed. Empty when it is about the whole item.
    pub parts: Vec<String>,
}

fn said(error: ApiError) -> String {
    error.message
}

fn detail(step: &AgentStep) -> Value {
    serde_json::from_str(&step.detail).unwrap_or_default()
}

fn doc(value: &Value) -> Option<Doc> {
    serde_json::from_value(value.clone()).ok()
}

pub(super) fn state_parts(state: &str) -> Option<Vec<String>> {
    let parts = state.strip_prefix(CONFLICT)?;
    Some(
        parts
            .split(':')
            .nth(1)
            .unwrap_or_default()
            .split(',')
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

fn steps_of(ctx: &Ctx, turn: i64) -> Result<Vec<AgentStep>, String> {
    let key = ctx.app.key().map_err(said)?;
    ctx.db()
        .agent_steps(key, turn)
        .map_err(|error| error.to_string())
}

fn mark(ctx: &Ctx, step: i64, state: &str) -> Result<(), String> {
    ctx.db()
        .set_agent_step_state(step, state)
        .map_err(|error| error.to_string())
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct UndoTool {
    turn: Option<String>,
}

pub(super) async fn tool(ctx: &Ctx, given: UndoTool) -> Result<Reply, String> {
    let seat = ctx.agent.as_ref().ok_or("no agent")?;
    let workspace = ctx.space().map_err(said)?.id.clone();
    let turns = ctx
        .db()
        .agent_turns(&workspace, 50)
        .map_err(|error| error.to_string())?;
    let turn = match given.turn {
        Some(text) => {
            let id: i64 = text.parse().map_err(|_| "there is no such turn")?;
            turns.iter().find(|turn| turn.id == id)
        }
        // The latest of this agent that still has something to take back. This very call may have
        // opened a turn of its own.
        None => {
            let mine = turns
                .iter()
                .filter(|turn| same_session(&turn.session, &seat.session))
                .filter(|turn| turn.undone_at.is_none());
            let mut found = None;
            for turn in mine {
                if steps_of(ctx, turn.id)?
                    .iter()
                    .any(|step| step.kind != "send")
                {
                    found = Some(turn);
                    break;
                }
            }
            found
        }
    };
    let turn = turn.ok_or("there is nothing to undo")?;
    // Another agent's work is not this one's to take back.
    if turn.by != seat.by.name {
        return Err("that turn belongs to another agent".into());
    }
    let names: Vec<AgentChange> = steps_of(ctx, turn.id)?
        .iter()
        .filter(|step| step.kind != "send" && step.state != UNDONE)
        .rev()
        .map(taken_back)
        .collect::<Result<_, _>>()
        .map_err(said)?;
    permit(ctx, Deed::Change, "change", || AgentAction::Change {
        changes: names,
    })
    .await?;
    let report = undo_turn(ctx, turn.id).await?;
    Ok(Reply::Data(
        serde_json::to_value(report).map_err(|error| error.to_string())?,
    ))
}

/// A conversation of the chat panel journals a line for each message, all of them its own.
fn same_session(turn: &str, seat: &str) -> bool {
    let chat = |session: &str| {
        let message = session.strip_prefix("chat:")?;
        Some(message.split_once(':')?.0.to_owned())
    };
    turn == seat || chat(turn).is_some_and(|one| chat(seat) == Some(one))
}

/// What the user is shown: the change the other way round.
fn taken_back(step: &AgentStep) -> Result<AgentChange, ApiError> {
    let (earlier, now) = step_diff(step)?;
    let what = match &*step.kind {
        "create" => AgentWhat::Deleted,
        "delete" => AgentWhat::Created,
        "move" => AgentWhat::Moved,
        _ => AgentWhat::Changed,
    };
    Ok(AgentChange {
        name: step.name.clone(),
        kind: None,
        after: match what {
            AgentWhat::Moved => String::new(),
            _ => earlier,
        },
        what,
        before: now,
    })
}

/// Who the panel shows for a turn that takes another one back. `program` then names the agent that
/// asked for it, and is empty when the user did.
pub(super) const UNDO: &str = "Undo";

/// A context that journals into a turn of its own.
fn journalling(ctx: &Ctx, turn: i64) -> Result<Ctx, String> {
    let (session, by) = (&format!("undo-{turn}"), UNDO);
    let asked = ctx.agent.as_ref().filter(|seat| !seat.session.is_empty());
    let who = asked.map_or("", |seat| seat.by.name.as_str());
    let workspace = ctx.space().map_err(said)?.id.clone();
    let turn = ctx
        .db()
        .agent_turn_for(&workspace, session, by, who, -1)
        .map_err(|error| error.to_string())?;
    let seat = match &ctx.agent {
        Some(seat) => seat.renamed(by, turn),
        None => Seat::person(by, turn),
    };
    let mut ctx = ctx.clone();
    ctx.agent = Some(Arc::new(seat));
    Ok(ctx)
}

pub(super) async fn undo_turn(ctx: &Ctx, turn: i64) -> Result<UndoReport, String> {
    // Pressed twice, the second one finds what the first left.
    let _one = ctx.app.agents().undoing.lock().await;
    let workspace = ctx.space().map_err(said)?.id.clone();
    let found = ctx
        .db()
        .agent_turn(&workspace, turn)
        .map_err(|error| error.to_string())?
        .ok_or("there is no such turn")?;
    let marks = marked(ctx)?;
    let back = journalling(ctx, turn)?;
    let mut report = UndoReport::default();
    let mut edits: Vec<AgentStep> = vec![];
    for step in steps_of(ctx, turn)?.into_iter().rev() {
        if step.kind == "send" {
            report.sent.push(step.name);
            continue;
        }
        if step.state == UNDONE || step.state == KEPT {
            continue;
        }
        if step.kind == "edit" {
            edits.push(step);
            continue;
        }
        undo_edits(&back, std::mem::take(&mut edits), &mut report).await?;
        undo_one(&back, &step, &mut report, false).await?;
    }
    undo_edits(&back, edits, &mut report).await?;
    ctx.db()
        .set_agent_turn_undone(found.id, Some(apivo_local::now()))
        .map_err(|error| error.to_string())?;
    // Undoing an undo brings the agent's change back, and its mark with it.
    if found.by != UNDO {
        unmark(ctx, turn, &marks)?;
    }
    report.sent.reverse();
    ctx.emit(AppEvent::AgentChanged);
    Ok(report)
}

/// `over` goes back even where the user has worked on it since.
async fn undo_one(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
    over: bool,
) -> Result<(), String> {
    match &*step.kind {
        "create" => undo_create(ctx, step, report, over).await,
        "delete" => undo_delete(ctx, step, report).await,
        "move" => undo_move(ctx, step, report, over).await,
        "variable" => undo_variable(ctx, step, report, over).await,
        "setting" => undo_setting(ctx, step, report, over).await,
        _ => Ok(()),
    }
}

/// The user has worked on it since: leaves it and lets them choose.
fn ask(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
    parts: Vec<String>,
) -> Result<(), String> {
    let state = format!("{CONFLICT}:{}", parts.join(","));
    report.needs_choice.push(AgentConflict {
        step: step.id,
        name: step.name.clone(),
        parts,
    });
    mark(ctx, step.id, &state)
}

/// There is nothing left to take back, such as an item the user deleted.
fn keep(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    report.kept.push(step.name.clone());
    mark(ctx, step.id, KEPT)
}

fn done(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    report.undone += 1;
    mark(ctx, step.id, UNDONE)
}
