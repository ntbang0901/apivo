//! Renaming a scenario, along with every place that calls it by the old name.

use s1post_store::{Doc, MonitorDoc, RunConfig, StoreError, Workspace, is_mock_scenario};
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
        let (mut doc, revision) = mock_doc(files, &id)?;
        if doc.scenarios.iter().any(|one| one.name == new) {
            let taken = format!("this mock already has a scenario named {new}");
            return Err(StoreError::Refused(taken));
        }
        let Some(scenario) = doc.scenarios.iter_mut().find(|one| one.name == old) else {
            let gone = format!("this mock has no scenario named {old}");
            return Err(StoreError::Refused(gone));
        };
        scenario.name.clone_from(&new);
        files.save(&id, Doc::Mock(Box::new(doc)), Some(&revision))?;
        follow(files, &id, &old, &new)?;
        Ok(())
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
    Ok(())
}

/// Saved run settings of collections and monitors call a scenario by name.
fn follow(files: &mut Workspace, mock: &str, from: &str, to: &str) -> Result<(), StoreError> {
    let renamed = |runs: &mut [RunConfig]| {
        let mut is_changed = false;
        for one in runs.iter_mut().flat_map(|run| &mut run.mocks) {
            if one.mock == mock && one.scenario == from {
                to.clone_into(&mut one.scenario);
                is_changed = true;
            }
        }
        is_changed
    };
    let collections: Vec<(String, Doc)> = files
        .entries()
        .filter(|entry| entry.problem.is_none())
        .filter_map(|entry| {
            let mut doc = entry.doc.as_ref().clone();
            let Doc::Collection(collection) = &mut doc else {
                return None;
            };
            renamed(&mut collection.runs).then(|| (entry.id.clone(), doc))
        })
        .collect();
    for (id, doc) in collections {
        files.save(&id, doc, None)?;
    }
    let monitors: Vec<(String, MonitorDoc)> = files
        .monitors()
        .iter()
        .filter(|entry| entry.problem.is_none())
        .filter_map(|entry| {
            let mut doc = entry.doc.as_ref().clone();
            renamed(std::slice::from_mut(&mut doc.run)).then(|| (entry.id.clone(), doc))
        })
        .collect();
    for (id, doc) in monitors {
        files.save_monitor(Some(&id), &doc, None)?;
    }
    Ok(())
}
