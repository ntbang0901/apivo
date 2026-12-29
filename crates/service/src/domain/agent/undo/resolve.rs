//! The user's answer where an undo met their own work.

use apivo_local::ChangeKind;
use apivo_store::{Doc, Save};
use serde_json::json;

use super::{
    KEPT, UNDONE, UndoReport, detail, journalling, mark, said, state_parts, steps_of, undo_one,
};
use crate::{ctx::Ctx, domain::agent::turn::Step};

/// Keep what the user has, or go back to before the agent.
pub(in crate::domain::agent) async fn resolve(
    ctx: &Ctx,
    turn: i64,
    step: i64,
    go_back: bool,
) -> Result<(), String> {
    let _one = ctx.app.agents().undoing.lock().await;
    let found = steps_of(ctx, turn)?.into_iter().find(|one| one.id == step);
    let found = found.ok_or("this change is no longer in the journal")?;
    let Some(parts) = state_parts(&found.state) else {
        return Ok(());
    };
    if !go_back {
        return mark(ctx, step, KEPT);
    }
    let back = journalling(ctx, turn)?;
    if found.kind != "edit" {
        return undo_one(&back, &found, &mut UndoReport::default(), true).await;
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
