//! Renaming a scenario, along with every place that calls it by the old name.

use s1post_store::{Doc, MonitorDoc, RunConfig, Save, StoreError, Workspace, is_mock_scenario};
use serde::Deserialize;
use ts_rs::TS;

use super::{code::mock_doc, plan};
use crate::{ApiError, AppEvent, ctx::Ctx};

#[derive(Deserialize, TS)]
pub(super) struct RenameScenario {
    mock: String,
    from: String,
    to: String,
}

pub(super) async fn rename(ctx: Ctx, params: RenameScenario) -> Result<(), ApiError> {
    let RenameScenario { mock, from, to } = params;
    if !is_mock_scenario(&to) {
        return Err(ApiError::invalid(
            "a scenario name may only hold lowercase letters, digits, - and _",
        ));
    }
    let running = ctx.app.mocks().get(&ctx.space()?.id, &mock);
    // Ask before writing: once the file is read again, a running mock falls back to the default scenario.
    let chosen = running.as_ref().map(|running| running.live.scenario());
    let (id, old, new) = (mock.clone(), from.clone(), to.clone());
    ctx.files(move |files| {
        let (doc, revision) = mock_doc(files, &id)?;
        let mut renamed = doc.clone();
        if doc.scenarios.iter().any(|one| one.name == new) {
            let taken = format!("this mock already has a scenario named {new}");
            return Err(StoreError::Refused(taken));
        }
        let Some(scenario) = renamed.scenarios.iter_mut().find(|one| one.name == old) else {
            let gone = format!("this mock has no scenario named {old}");
            return Err(StoreError::Refused(gone));
        };
        scenario.name.clone_from(&new);
        let mut before = vec![latest(id.clone(), Doc::Mock(Box::new(doc)))];
        let mut after = vec![Save {
            expected: Some(revision),
            ..latest(id.clone(), Doc::Mock(Box::new(renamed)))
        }];
        for (old, new) in collections_using(files, &id, &old, &new) {
            before.push(old);
            after.push(new);
        }
        files.save_all(after)?;
        // Monitors are written one by one, so a failure there puts everything back.
        rename_in_monitors(files, &id, &old, &new).inspect_err(|_| {
            let _ = rename_in_monitors(files, &id, &new, &old);
            let _ = files.save_all(before);
        })
    })
    .await?;
    if let (Some(running), Some((scenario, faults))) = (running, chosen)
        && scenario == from
        && let Ok((plan, _)) = plan::build(&ctx, &mock).await
    {
        running.live.swap(plan);
        running.live.use_scenario(&to, faults);
    }
    ctx.emit(AppEvent::MocksChanged);
    ctx.emit(AppEvent::ScenarioRenamed { mock, from, to });
    Ok(())
}

fn latest(id: String, doc: Doc) -> Save {
    let expected = None;
    Save { id, doc, expected }
}

/// Saved run settings call a scenario by name.
fn rename_in(runs: &mut [RunConfig], mock: &str, from: &str, to: &str) -> bool {
    let mut is_changed = false;
    for one in runs.iter_mut().flat_map(|run| &mut run.mocks) {
        if one.mock == mock && one.scenario == from {
            to.clone_into(&mut one.scenario);
            is_changed = true;
        }
    }
    is_changed
}

/// Each collection that names the scenario, as it is and as it should become.
fn collections_using(files: &Workspace, mock: &str, from: &str, to: &str) -> Vec<(Save, Save)> {
    files
        .entries()
        .filter(|entry| entry.problem.is_none())
        .filter_map(|entry| {
            let mut doc = entry.doc.as_ref().clone();
            let Doc::Collection(collection) = &mut doc else {
                return None;
            };
            let is_changed = rename_in(&mut collection.runs, mock, from, to);
            is_changed.then(|| {
                let old = latest(entry.id.clone(), entry.doc.as_ref().clone());
                (old, latest(entry.id.clone(), doc))
            })
        })
        .collect()
}

fn rename_in_monitors(
    files: &mut Workspace,
    mock: &str,
    from: &str,
    to: &str,
) -> Result<(), StoreError> {
    let monitors: Vec<(String, MonitorDoc)> = files
        .monitors()
        .iter()
        .filter(|entry| entry.problem.is_none())
        .filter_map(|entry| {
            let mut doc = entry.doc.as_ref().clone();
            let is_changed = rename_in(std::slice::from_mut(&mut doc.run), mock, from, to);
            is_changed.then(|| (entry.id.clone(), doc))
        })
        .collect();
    for (id, doc) in monitors {
        files.save_monitor(Some(&id), &doc, None)?;
    }
    Ok(())
}
