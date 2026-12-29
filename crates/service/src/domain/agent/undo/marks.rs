//! The mark on tree rows an agent changed, once a turn was taken back.

use std::collections::HashSet;

use super::{UNDO, UNDONE, said, steps_of};
use crate::{ctx::Ctx, space::lock};

/// How far back to look for other changes to the same items.
const TURNS: u32 = 100;

pub(super) fn marked(ctx: &Ctx) -> Result<HashSet<String>, String> {
    let workspace = &ctx.space().map_err(said)?.id;
    let all = lock(&ctx.app.agents().touched);
    Ok(all.get(workspace).cloned().unwrap_or_default())
}

/// An item that is as it was before the agent carries no mark, unless another turn left one that
/// nobody has looked at. `before` holds the marks from before the undo.
pub(super) fn unmark(ctx: &Ctx, turn: i64, before: &HashSet<String>) -> Result<(), String> {
    let mut back = HashSet::new();
    let mut left = HashSet::new();
    for step in steps_of(ctx, turn)? {
        match step.state == UNDONE {
            true => back.insert(step.item),
            false => left.insert(step.item),
        };
    }
    let workspace = &ctx.space().map_err(said)?.id;
    let turns = ctx
        .db()
        .agent_turns(workspace, TURNS)
        .map_err(|error| error.to_string())?;
    for other in turns {
        if other.id != turn && other.by != UNDO && other.undone_at.is_none() {
            let steps = steps_of(ctx, other.id)?;
            left.extend(steps.into_iter().map(|step| step.item));
        }
    }
    if let Some(marks) = lock(&ctx.app.agents().touched).get_mut(workspace) {
        marks.retain(|id| !back.contains(id) || (left.contains(id) && before.contains(id)));
    }
    Ok(())
}
