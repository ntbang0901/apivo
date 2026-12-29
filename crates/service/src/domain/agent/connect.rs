//! How far this agent may go here. The first touch asks the user.

use apivo_agent::policy::Access;

use super::permit::{AgentAction, question};
use crate::{AppEvent, ctx::Ctx, domain::asks::Answer};

const DECLINED: &str = "The user did not let this agent connect to the workspace.";

pub(super) async fn access(ctx: &Ctx) -> Result<Access, String> {
    let seat = ctx.agent.as_ref().ok_or_else(|| DECLINED.to_owned())?;
    let workspace = ctx.space().map_err(|error| error.message)?.id.clone();
    let known = || -> Result<Option<Access>, String> {
        let found = ctx.db().agent_connection(&workspace, &seat.by.name);
        let found = found.map_err(|error| error.to_string())?;
        // A level nobody can read is the lowest, never a reason to ask again and widen it.
        Ok(found.map(|one| Access::read(&one.access).unwrap_or_default()))
    };
    if let Some(access) = known()? {
        return Ok(access);
    }
    // Nobody is there to ask, so nothing beyond reading is granted or remembered.
    if !ctx.app.is_heard() {
        return Ok(Access::Read);
    }
    let _one_question = ctx.app.agents().connecting.lock().await;
    if let Some(access) = known()? {
        return Ok(access);
    }
    let access = match question(ctx, AgentAction::Connect, false, true).await? {
        Answer::ReadOnly => Access::Read,
        Answer::Once | Answer::Turn | Answer::Always => Access::Ask,
        Answer::Deny | Answer::Filled(_) => return Err(DECLINED.to_owned()),
    };
    ctx.db()
        .set_agent_connection(&workspace, &seat.by.name, &seat.by.program, access.name())
        .map_err(|error| error.to_string())?;
    ctx.emit(AppEvent::AgentChanged);
    Ok(access)
}
