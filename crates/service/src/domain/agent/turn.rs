//! The journal of what an agent did, written before each change so a turn can be taken back.

use serde_json::Value;

use crate::{ApiError, AppEvent, ctx::Ctx, space::lock};

/// An open line of the journal.
pub(super) struct Step {
    turn: i64,
    id: i64,
    /// A send changes no item, so it leaves no mark in the tree.
    changes: bool,
}

impl Step {
    /// Call before changing anything. `detail` holds what is needed to take the change back.
    pub fn begin(
        ctx: &Ctx,
        kind: &str,
        item: &str,
        name: &str,
        detail: &Value,
    ) -> Result<Self, ApiError> {
        let turn = ctx.agent.as_ref().map_or(0, |seat| seat.turn);
        let key = ctx.app.key()?;
        let id = ctx
            .db()
            .add_agent_step(key, turn, kind, item, name, &detail.to_string())?;
        Ok(Self {
            turn,
            id,
            changes: kind != "send",
        })
    }

    /// The change happened; `detail` now tells what it turned out to be.
    pub fn done(self, ctx: &Ctx, item: &str, detail: &Value) -> Result<(), ApiError> {
        let key = ctx.app.key()?;
        ctx.db()
            .finish_agent_step(key, self.turn, self.id, item, &detail.to_string())?;
        if self.changes {
            touch(ctx, &[item.to_owned()])?;
        } else {
            ctx.emit(AppEvent::AgentChanged);
        }
        Ok(())
    }

    /// Nothing changed after all.
    pub fn drop(self, ctx: &Ctx) {
        // A line left behind reads as never carried out, which undo skips.
        let _ = ctx.db().drop_agent_step(self.id);
    }
}

/// Marks items in the tree as changed by an agent until the user opens them.
pub(super) fn touch(ctx: &Ctx, ids: &[String]) -> Result<(), ApiError> {
    let workspace = ctx.space()?.id.clone();
    let real = ids.iter().filter(|id| !id.is_empty()).cloned();
    lock(&ctx.app.agents().touched)
        .entry(workspace)
        .or_default()
        .extend(real);
    ctx.emit(AppEvent::AgentChanged);
    Ok(())
}
