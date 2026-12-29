//! Taking back variables and settings, as long as they still hold what the agent set.

use apivo_local::AgentStep;
use serde_json::{Value, json};

use super::{UndoReport, ask, detail, done, keep, said};
use crate::{
    AppEvent,
    ctx::Ctx,
    domain::agent::{run::route, settings_tool::nested, turn::Step, variables::local_value},
};

pub(super) async fn undo_variable(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
    over: bool,
) -> Result<(), String> {
    let detail = detail(step);
    let scope = detail["scope"].as_str().unwrap_or_default().to_owned();
    let secret = detail["secret"] == true;
    let wanted = scope.clone();
    let is_there = ctx.files(move |files| Ok(files.get(&wanted).is_ok()));
    if !is_there.await.map_err(said)? {
        return keep(ctx, step, report);
    }
    let now = local_value(ctx, &scope, &step.name, secret)?;
    // Already back, by an undo cut short.
    if now == detail["before"] {
        return done(ctx, step, report);
    }
    if now != detail["after"] && !over {
        return ask(ctx, step, report, vec![]);
    }
    let workspace = ctx.space().map_err(said)?.id.clone();
    let redo = json!({
        "scope": scope, "secret": secret, "before": now, "after": detail["before"],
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

pub(super) async fn undo_setting(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
    over: bool,
) -> Result<(), String> {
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
    if current != detail["after"] && !over {
        return ask(ctx, step, report, vec![]);
    }
    let redo = json!({ "name": name, "before": current, "after": detail["before"] });
    let line = Step::begin(ctx, "setting", "", &name, &redo).map_err(said)?;
    let change = json!({ "change": nested(&name, detail["before"].clone()) });
    route(ctx, "settings.change", change).await?;
    line.done(ctx, "", &redo).map_err(said)?;
    done(ctx, step, report)
}
