//! Picks a version where two machines edited the same thing, and undoes the pick.

use std::collections::VecDeque;

use s1post_store::{Kind, content_from_yaml, merge_content, new_id};
use s1post_sync::{Asking, Disk, Node, Snapshot, Trouble};
use s1post_wire::Content;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    asking::{failed, gone, mixture, name_of},
    session::lock,
    sides::{Who, other_of, other_side, writer},
    state::publish,
    view::{current, linked},
};
use crate::{ApiError, ctx::Ctx, domain::remote::CLIENT, route::Route};

/// Picks still undoable.
const UNDOS: usize = 20;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("sync.answer", answer),
        Route::new("sync.undoAnswer", undo_answer),
    ]
}

/// Enough to restore the state before the pick.
pub(crate) struct Undo {
    id: String,
    item: String,
    before: Content,
    /// What that pick left in the file.
    after: Content,
    asking: Asking,
    /// The item created when keeping both.
    added: Option<String>,
}

#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum AnswerWith {
    /// Keep the version in use.
    Mine,
    /// Take the other for conflicting parts.
    Theirs,
    /// Take the other only for places in `other`.
    Picked,
    /// The user's own merge.
    Merged,
    /// Keep the version in use and save the other as a new item.
    Both,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct Answering {
    question: String,
    take: AnswerWith,
    /// Keys of places taken from the other, when `take` is `picked`.
    other: Option<Vec<String>>,
    /// YAML the user merged, when `take` is `merged`.
    text: Option<String>,
    /// The text the user started merging from. Changes to the file while they merged are kept.
    from: Option<String>,
}

#[derive(Serialize, TS)]
struct Answered {
    /// Pass back to `sync.undoAnswer`.
    undo: String,
    /// The item just created when keeping both.
    added: Option<String>,
}

/// `wanted` was written from `from` while the content is now `now`: merge so later changes are not
/// overwritten.
fn carry_over(from: &Content, now: &Content, wanted: Content) -> Result<Content, Trouble> {
    if from == now {
        return Ok(wanted);
    }
    let (merged, clashes) = merge_content(Some(from), now, &wanted);
    if clashes.is_empty() {
        return Ok(merged);
    }
    Err(Trouble::Failed(
        "the same part of this item changed again in the meantime, so nothing was overwritten. \
         Review the conflict again to see the latest version"
            .into(),
    ))
}

/// Only self-standing items get a second copy: copying a folder would lose its contents.
fn copyable(kind: &str) -> bool {
    kind == "environment" || serde_json::from_value::<Kind>(kind.into()).is_ok_and(Kind::is_item)
}

/// The item holding the other version, right after the one in use. `by` is empty when the author is
/// unknown.
fn beside(node: &Node, other: Content, by: &str) -> Node {
    let mut content = other;
    let name = name_of(&content);
    let owner = if by.is_empty() {
        "other copy".to_owned()
    } else {
        format!("{by}'s copy")
    };
    content.insert("name".into(), format!("{name} ({owner})").into());
    let mut place = node.place.clone();
    place.order = place.order.saturating_add(1);
    Node {
        kind: node.kind.clone(),
        place,
        content,
        broken: false,
    }
}

async fn answer(ctx: Ctx, params: Answering) -> Result<Answered, ApiError> {
    let (space, session) = linked(&ctx)?;
    // The copy's name is in a shared file, so "you" must become the clicker's user name.
    let me = signed_in_name(&ctx, &space.id)?;
    let Answering {
        question,
        take,
        other: taken,
        text,
        from,
    } = params;
    let undo = session
        .with_engine(&ctx.app, &space, move |engine, disk| {
            let asking = engine.state().questions.get(&question);
            let asking = asking
                .filter(|asking| !asking.question.settled)
                .cloned()
                .ok_or_else(gone)?;
            let local: Snapshot = disk.snapshot()?;
            let item = asking.question.item.clone();
            let node = local
                .get(&item)
                .filter(|node| !node.broken)
                .ok_or_else(gone)?;
            let other = other_of(&node.content, &asking.question);
            let chosen = match take {
                AnswerWith::Mine | AnswerWith::Both => None,
                AnswerWith::Theirs => Some(other.clone()),
                AnswerWith::Picked => {
                    let taken = taken.unwrap_or_default();
                    Some(mixture(node, &asking.question, &taken)?)
                }
                AnswerWith::Merged => {
                    let read = |text: &str| content_from_yaml(&node.kind, text).map_err(failed);
                    let merged = read(&text.unwrap_or_default())?;
                    Some(match from {
                        Some(from) => carry_over(&read(&from)?, &node.content, merged)?,
                        None => merged,
                    })
                }
            };
            let mut added = None;
            if matches!(take, AnswerWith::Both) {
                if !copyable(&node.kind) {
                    return Err(Trouble::Failed(
                        "only requests and environments can keep both versions".into(),
                    ));
                }
                let by = match writer(&asking, other_side(&node.content, &asking.question)) {
                    Who::Person { name } => name,
                    Who::You => me,
                    Who::Had | Who::Unknown => String::new(),
                };
                let id = new_id();
                disk.put(&id, &beside(node, other, &by))?;
                added = Some(id);
            }
            if let Some(content) = chosen.filter(|content| *content != node.content) {
                let kind = content.get("kind").and_then(Value::as_str);
                let next = Node {
                    kind: kind.unwrap_or(&node.kind).to_owned(),
                    content,
                    ..node.clone()
                };
                disk.put(&item, &next)?;
            }
            disk.settle()?;
            engine.answer(disk, &question)?;
            // Read back rather than trust what was just written: typed secrets are not part of the
            // content.
            let after = disk.snapshot()?.remove(&item).ok_or_else(gone)?.content;
            Ok(Undo {
                id: new_id(),
                before: node.content.clone(),
                after,
                item,
                asking,
                added,
            })
        })
        .await?;
    let answered = Answered {
        undo: undo.id.clone(),
        added: undo.added.clone(),
    };
    remember(&mut lock(&session.undo), undo);
    session.wake.notify_one();
    publish(&ctx.app, &session);
    Ok(answered)
}

fn signed_in_name(ctx: &Ctx, workspace: &str) -> Result<String, ApiError> {
    let link = ctx.db().sync_link(workspace)?;
    let sessions = ctx.db().sessions(CLIENT)?;
    let found = sessions
        .into_iter()
        .find(|one| link.as_ref().is_some_and(|link| link.remote == one.remote));
    Ok(found.map(|one| one.name).unwrap_or_default())
}

fn remember(list: &mut VecDeque<Undo>, undo: Undo) {
    list.push_back(undo);
    while list.len() > UNDOS {
        list.pop_front();
    }
}

#[derive(Deserialize, TS)]
struct UndoId {
    undo: String,
}

async fn undo_answer(ctx: Ctx, params: UndoId) -> Result<(), ApiError> {
    let (space, session) = linked(&ctx)?;
    let undo = {
        let mut list = lock(&session.undo);
        let at = list.iter().position(|undo| undo.id == params.undo);
        at.and_then(|at| list.remove(at))
    };
    let undo = undo.ok_or_else(|| ApiError::refused("this choice can no longer be undone"))?;
    session
        .with_engine(&ctx.app, &space, move |engine, disk| {
            let local = disk.snapshot()?;
            let node = local
                .get(&undo.item)
                .filter(|node| !node.broken)
                .ok_or_else(gone)?;
            let content = carry_over(&undo.after, &node.content, undo.before)?;
            if let Some(added) = &undo.added
                && local.contains_key(added)
            {
                disk.throw_own(added)?;
            }
            if node.content != content {
                let kind = content.get("kind").and_then(Value::as_str);
                let back = Node {
                    kind: kind.unwrap_or(&node.kind).to_owned(),
                    content,
                    ..node.clone()
                };
                disk.put(&undo.item, &back)?;
            }
            disk.settle()?;
            engine.reopen(disk, undo.asking)
        })
        .await?;
    session.wake.notify_one();
    publish(&ctx.app, &session);
    current(&ctx).map(drop)
}
