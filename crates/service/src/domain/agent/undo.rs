//! Taking a whole turn back, newest change first, keeping what the user edited since. The undo is a
//! turn of its own, so undoing it redoes.

use std::{collections::BTreeMap, sync::Arc};

use apivo_agent::policy::Deed;
use apivo_local::{AgentStep, ChangeKind};
use apivo_store::{Doc, Place, Placed, Save, StoreError, Tree, merge_lines};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::{
    Seat,
    permit::{AgentAction, AgentChange, AgentWhat, permit},
    run::{Reply, route},
    settings_tool::nested,
    turn::{Step, touch},
    variables::local_value,
};
use crate::{ApiError, AppEvent, ctx::Ctx};

/// A part both the agent and the user changed, waiting for the user to choose.
const CONFLICT: &str = "conflict";
/// Left as it is because the user has worked on it since.
const KEPT: &str = "kept";
const UNDONE: &str = "undone";

#[derive(Clone, Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UndoReport {
    pub undone: u32,
    pub needs_choice: Vec<AgentConflict>,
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
    /// The parts both changed. Empty when the whole item was left alone.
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
        // The latest of this agent that still has something to take back.
        None => turns
            .iter()
            .find(|turn| turn.session == seat.session && turn.undone_at.is_none()),
    };
    let turn = turn.ok_or("there is nothing to undo")?;
    // Another agent's work is not this one's to take back.
    if turn.by != seat.by.name {
        return Err("that turn belongs to another agent".into());
    }
    let names: Vec<AgentChange> = steps_of(ctx, turn.id)?
        .iter()
        .filter(|step| step.kind != "send")
        .map(|step| AgentChange {
            name: step.name.clone(),
            kind: None,
            what: AgentWhat::Changed,
            before: String::new(),
            after: format!("undo: {}", step.kind),
        })
        .collect();
    permit(ctx, Deed::Change, "change", || AgentAction::Change {
        changes: names,
    })
    .await?;
    let report = undo_turn(ctx, turn.id).await?;
    Ok(Reply::Data(
        serde_json::to_value(report).map_err(|error| error.to_string())?,
    ))
}

/// A context that journals into a turn of its own, named for the panel.
fn journalling(ctx: &Ctx, session: &str, by: &str) -> Result<Ctx, String> {
    let workspace = ctx.space().map_err(said)?.id.clone();
    let turn = ctx
        .db()
        .agent_turn_for(&workspace, session, by, "", -1)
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
    let workspace = ctx.space().map_err(said)?.id.clone();
    let found = ctx
        .db()
        .agent_turn(&workspace, turn)
        .map_err(|error| error.to_string())?
        .ok_or("there is no such turn")?;
    let back = journalling(ctx, &format!("undo-{turn}"), "Undo")?;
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
        match &*step.kind {
            "create" => undo_create(&back, &step, &mut report).await?,
            "delete" => undo_delete(&back, &step, &mut report).await?,
            "move" => undo_move(&back, &step, &mut report).await?,
            "variable" => undo_variable(&back, &step, &mut report).await?,
            "setting" => undo_setting(&back, &step, &mut report).await?,
            _ => {}
        }
    }
    undo_edits(&back, edits, &mut report).await?;
    ctx.db()
        .set_agent_turn_undone(found.id, Some(apivo_local::now()))
        .map_err(|error| error.to_string())?;
    report.sent.reverse();
    ctx.emit(AppEvent::AgentChanged);
    Ok(report)
}

fn keep(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    report.needs_choice.push(AgentConflict {
        step: step.id,
        name: step.name.clone(),
        parts: vec![],
    });
    mark(ctx, step.id, KEPT)
}

fn done(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    report.undone += 1;
    mark(ctx, step.id, UNDONE)
}

/// All edits between two other changes are written together: all of them or none.
async fn undo_edits(
    ctx: &Ctx,
    steps: Vec<AgentStep>,
    report: &mut UndoReport,
) -> Result<(), String> {
    if steps.is_empty() {
        return Ok(());
    }
    let ids: Vec<String> = steps.iter().map(|step| step.item.clone()).collect();
    let now = ctx
        .files(move |files| {
            files.reload()?;
            Ok(ids
                .iter()
                .filter_map(|id| Some((id.clone(), files.get(id).ok()?.clone())))
                .collect::<BTreeMap<_, _>>())
        })
        .await
        .map_err(said)?;
    let mut docs: BTreeMap<String, Doc> = now
        .iter()
        .map(|(id, entry)| (id.clone(), entry.doc.as_ref().clone()))
        .collect();
    let mut outcomes = vec![];
    for step in &steps {
        let detail = detail(step);
        let (Some(before), Some(after), Some(current)) = (
            doc(&detail["before"]),
            doc(&detail["after"]),
            docs.get(&step.item),
        ) else {
            outcomes.push((step, None));
            continue;
        };
        let merged = merge_lines(&after, current, &before).map_err(|error| error.to_string())?;
        outcomes.push((step, Some(merged.conflicts)));
        docs.insert(step.item.clone(), merged.doc);
    }
    let mut saves = vec![];
    let mut journal = vec![];
    for (id, entry) in &now {
        let Some(next) = docs.get(id).filter(|next| **next != *entry.doc) else {
            continue;
        };
        let detail = json!({ "before": entry.doc.as_ref(), "after": next });
        journal.push(Step::begin(ctx, "edit", id, next.name(), &detail).map_err(said)?);
        saves.push((
            Save {
                id: id.clone(),
                doc: next.clone(),
                expected: Some(entry.revision.clone()),
            },
            detail,
        ));
    }
    let writes: Vec<Save> = saves.iter().map(|(save, _)| save.clone()).collect();
    ctx.files_as(Some(ChangeKind::Agent), move |files| files.save_all(writes))
        .await
        .map_err(said)?;
    for (step, (save, detail)) in journal.into_iter().zip(&saves) {
        step.done(ctx, &save.id, detail).map_err(said)?;
    }
    for (step, conflicts) in outcomes {
        match conflicts {
            None => keep(ctx, step, report)?,
            Some(parts) if parts.is_empty() => done(ctx, step, report)?,
            Some(parts) => {
                report.needs_choice.push(AgentConflict {
                    step: step.id,
                    name: step.name.clone(),
                    parts: parts.clone(),
                });
                mark(ctx, step.id, &format!("{CONFLICT}:{}", parts.join(",")))?;
            }
        }
    }
    Ok(())
}

async fn undo_create(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    let detail = detail(step);
    let created: Vec<(String, Option<Doc>)> = detail["docs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| {
            let id = one["id"].as_str().unwrap_or_default().to_owned();
            (id, doc(&one["doc"]))
        })
        .collect();
    let roots: Vec<String> = detail["ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect();
    let (known, tops) = (created, roots.clone());
    let (present, touched) = ctx
        .files(move |files| {
            let mut present = vec![];
            let mut touched = false;
            for id in &tops {
                let Ok(tree) = files.tree(id) else { continue };
                present.push((id.clone(), tree.clone()));
                tree.visit(&mut |one| {
                    let was = known.iter().find(|(known, _)| *known == one.id);
                    // Added or edited by someone else since.
                    touched |= was.is_none_or(|(_, doc)| doc.as_ref() != Some(one.doc.as_ref()));
                });
            }
            Ok((present, touched))
        })
        .await
        .map_err(said)?;
    if touched {
        return keep(ctx, step, report);
    }
    for (id, tree) in present {
        remove(ctx, &tree, None).await?;
        touch(ctx, &[id]).map_err(said)?;
    }
    done(ctx, step, report)
}

/// Moves to the trash and journals it, so the undo can itself be undone.
async fn remove(ctx: &Ctx, tree: &Tree, parent: Option<&str>) -> Result<(), String> {
    fn whole(tree: &Tree) -> Value {
        json!({
            "id": tree.id,
            "doc": tree.doc.as_ref(),
            "children": tree.children.iter().map(whole).collect::<Vec<_>>(),
        })
    }
    let id = tree.id.clone();
    let parent = match parent {
        Some(parent) => Some(parent.to_owned()),
        None => ctx
            .files(move |files| Ok(files.get(&id)?.parent.clone()))
            .await
            .map_err(said)?,
    };
    let mut detail = json!({ "tree": whole(tree), "parent": parent });
    let step = Step::begin(ctx, "delete", &tree.id, tree.doc.name(), &detail).map_err(said)?;
    let removed = route(ctx, "item.remove", json!({ "ids": [tree.id] })).await?;
    detail["trash"] = removed["trash"][0].clone();
    step.done(ctx, &tree.id, &detail).map_err(said)
}

fn rebuild(value: &Value) -> Option<Tree> {
    Some(Tree {
        id: value["id"].as_str()?.to_owned(),
        doc: Arc::new(doc(&value["doc"])?),
        children: value["children"]
            .as_array()?
            .iter()
            .map(rebuild)
            .collect::<Option<_>>()?,
    })
}

async fn undo_delete(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    let detail = detail(step);
    let id = step.item.clone();
    let wanted = id.clone();
    let is_there = ctx
        .files(move |files| Ok(files.get(&wanted).is_ok()))
        .await
        .map_err(said)?;
    if is_there {
        return done(ctx, step, report);
    }
    let restored = match detail["trash"].as_str() {
        Some(trash) => route(ctx, "trash.restore", json!({ "id": trash }))
            .await
            .is_ok(),
        None => false,
    };
    if !restored {
        // The trash was emptied; the journal still holds the content.
        let tree = rebuild(&detail["tree"]).ok_or("the journal of this deletion is damaged")?;
        let parent = detail["parent"].as_str().map(str::to_owned);
        let put = ctx
            .files_as(Some(ChangeKind::Agent), move |files| {
                let parent = parent.filter(|id| files.get(id).is_ok());
                let place = Place {
                    parent,
                    index: None,
                };
                files.insert(&tree, &place)
            })
            .await;
        if put.is_err() {
            return keep(ctx, step, report);
        }
    }
    let wanted = id.clone();
    let docs = ctx
        .files(move |files| {
            let mut docs = vec![];
            files.tree(&wanted)?.visit(&mut |one| {
                docs.push(json!({ "id": one.id, "doc": one.doc.as_ref() }));
            });
            Ok(docs)
        })
        .await
        .map_err(said)?;
    let redo = json!({ "ids": [id], "docs": docs });
    let line = Step::begin(ctx, "create", &id, &step.name, &redo).map_err(said)?;
    line.done(ctx, &id, &redo).map_err(said)?;
    done(ctx, step, report)
}

async fn undo_move(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    let detail = detail(step);
    let places: Vec<Placed> = serde_json::from_value(detail["places"].clone()).unwrap_or_default();
    if places.is_empty() {
        return redo_move(ctx, step, report).await;
    }
    let id = step.item.clone();
    let expected = detail["parent"].as_str().map(str::to_owned);
    let wanted = id.clone();
    let from = detail["places"][0]["parent"].as_str().map(str::to_owned);
    let is_back = ctx
        .files(move |files| Ok(files.get(&wanted)?.parent.clone()))
        .await
        .map_err(said)?;
    if from != expected && is_back == from {
        return done(ctx, step, report);
    }
    let wanted = id.clone();
    let moved = ctx
        .files_as(Some(ChangeKind::Agent), move |files| {
            let entry = files.get(&wanted)?;
            if entry.parent != expected {
                return Ok(None);
            }
            let siblings = match &entry.parent {
                Some(parent) => files.get(parent)?.children.clone(),
                None => vec![],
            };
            let index = siblings.iter().position(|one| *one == wanted);
            let parent = entry.parent.clone();
            files.put_back(&places)?;
            Ok::<_, StoreError>(Some((parent, index)))
        })
        .await
        .map_err(said)?;
    let Some((parent, index)) = moved else {
        return keep(ctx, step, report);
    };
    let wanted = id.clone();
    let now = ctx
        .files(move |files| Ok(files.get(&wanted)?.parent.clone()))
        .await
        .map_err(said)?;
    // Undoing the undo puts it where the agent had put it.
    let redo = json!({ "places": [], "parent": now, "from": parent, "index": index });
    let line = Step::begin(ctx, "move", &id, &step.name, &redo).map_err(said)?;
    line.done(ctx, &id, &redo).map_err(said)?;
    done(ctx, step, report)
}

/// Undoing the undo of a move takes it back to where the agent had put it.
async fn redo_move(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    let detail = detail(step);
    let id = step.item.clone();
    let expected = detail["parent"].as_str().map(str::to_owned);
    let wanted = id.clone();
    let parent = ctx
        .files(move |files| Ok(files.get(&wanted)?.parent.clone()))
        .await
        .map_err(said)?;
    let Some(from) = detail["from"].as_str() else {
        return keep(ctx, step, report);
    };
    if parent != expected {
        return keep(ctx, step, report);
    }
    let params = json!({ "ids": [id], "place": { "parent": from, "index": detail["index"] } });
    let moved = route(ctx, "item.move", params).await?;
    let redo = json!({ "places": moved["undo"], "parent": from });
    let line = Step::begin(ctx, "move", &id, &step.name, &redo).map_err(said)?;
    line.done(ctx, &id, &redo).map_err(said)?;
    done(ctx, step, report)
}

async fn undo_variable(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    let detail = detail(step);
    let scope = detail["scope"].as_str().unwrap_or_default().to_owned();
    let secret = detail["secret"] == true;
    let now = local_value(ctx, &scope, &step.name, secret)?;
    // Already back, by an undo cut short.
    if now == detail["before"] {
        return done(ctx, step, report);
    }
    if now != detail["after"] {
        return keep(ctx, step, report);
    }
    let workspace = ctx.space().map_err(said)?.id.clone();
    let redo = json!({
        "scope": scope, "secret": secret, "before": detail["after"], "after": detail["before"],
    });
    let line = Step::begin(ctx, "variable", &scope, &step.name, &redo).map_err(said)?;
    match &detail["before"] {
        Value::Null if secret => {
            let owner = ctx.secret_owner(&scope).map_err(said)?;
            ctx.db()
                .remove_secret(&owner, &step.name)
                .map_err(|error| error.to_string())?;
        }
        Value::Null => ctx
            .db()
            .forget_local_value(&workspace, &scope, &step.name)
            .map_err(|error| error.to_string())?,
        before => ctx
            .set_value(&scope, &step.name, before, secret)
            .map_err(said)?,
    }
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![scope.clone()],
    });
    line.done(ctx, &scope, &redo).map_err(said)?;
    done(ctx, step, report)
}

async fn undo_setting(ctx: &Ctx, step: &AgentStep, report: &mut UndoReport) -> Result<(), String> {
    let detail = detail(step);
    let name = step.name.clone();
    let now = route(ctx, "settings.get", json!({})).await?;
    let current = now
        .pointer(&format!("/{}", name.replace('.', "/")))
        .cloned()
        .unwrap_or_default();
    if current == detail["before"] {
        return done(ctx, step, report);
    }
    if current != detail["after"] {
        return keep(ctx, step, report);
    }
    let redo = json!({ "name": name, "before": detail["after"], "after": detail["before"] });
    let line = Step::begin(ctx, "setting", "", &name, &redo).map_err(said)?;
    let change = json!({ "change": nested(&name, detail["before"].clone()) });
    route(ctx, "settings.change", change).await?;
    line.done(ctx, "", &redo).map_err(said)?;
    done(ctx, step, report)
}

/// The user's choice for a part both sides changed: keep theirs, or go back to before the agent.
pub(super) async fn resolve(ctx: &Ctx, turn: i64, step: i64, go_back: bool) -> Result<(), String> {
    let found = steps_of(ctx, turn)?.into_iter().find(|one| one.id == step);
    let found = found.ok_or("this change is no longer in the journal")?;
    let Some(parts) = state_parts(&found.state) else {
        return Ok(());
    };
    if !go_back {
        return mark(ctx, step, KEPT);
    }
    let before = detail(&found)["before"].clone();
    let id = found.item.clone();
    let wanted = id.clone();
    let (now, revision) = ctx
        .files(move |files| {
            files.reload()?;
            let entry = files.get(&wanted)?;
            Ok((entry.doc.clone(), entry.revision.clone()))
        })
        .await
        .map_err(said)?;
    let mut next = serde_json::to_value(now.as_ref()).map_err(|error| error.to_string())?;
    let fields = next.as_object_mut().ok_or("the item cannot be read")?;
    for part in parts {
        match before.get(&part) {
            Some(value) => fields.insert(part, value.clone()),
            None => fields.remove(&part),
        };
    }
    let next: Doc = serde_json::from_value(next).map_err(|error| error.to_string())?;
    let back = journalling(ctx, &format!("undo-{turn}"), "Undo")?;
    let redo = json!({ "before": now.as_ref(), "after": next });
    let line = Step::begin(&back, "edit", &id, next.name(), &redo).map_err(said)?;
    let save = Save {
        id: id.clone(),
        doc: next,
        expected: Some(revision),
    };
    back.files_as(Some(ChangeKind::Agent), move |files| {
        files.save_all(vec![save])
    })
    .await
    .map_err(said)?;
    line.done(&back, &id, &redo).map_err(said)?;
    mark(ctx, step, UNDONE)
}
