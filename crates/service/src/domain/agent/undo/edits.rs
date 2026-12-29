//! Taking edits back by merging, so what the user wrote since stays.

use std::collections::BTreeMap;

use apivo_local::{AgentStep, ChangeKind};
use apivo_store::{Doc, Save, merge_lines};
use serde_json::json;

use super::{UndoReport, ask, detail, doc, done, keep, said};
use crate::{ctx::Ctx, domain::agent::turn::Step};

/// All edits between two other changes are written together: all of them or none.
pub(super) async fn undo_edits(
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
                .filter_map(|id| {
                    let entry = files.get(id).ok()?;
                    // Writing over a file that cannot be read would lose what is in it.
                    entry.problem.is_none().then(|| (id.clone(), entry.clone()))
                })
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
    let written = ctx
        .files_as(Some(ChangeKind::Agent), move |files| files.save_all(writes))
        .await;
    if let Err(error) = written {
        journal.into_iter().for_each(|step| step.drop(ctx));
        return Err(error.message);
    }
    for (step, (save, detail)) in journal.into_iter().zip(&saves) {
        step.done(ctx, &save.id, detail).map_err(said)?;
    }
    for (step, conflicts) in outcomes {
        match conflicts {
            None => keep(ctx, step, report)?,
            Some(parts) if parts.is_empty() => done(ctx, step, report)?,
            Some(parts) => ask(ctx, step, report, parts)?,
        }
    }
    Ok(())
}
