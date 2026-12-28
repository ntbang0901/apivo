//! Things that will stop a monitor or make it behave unexpectedly, told before it runs.

use s1post_store::{Doc, MonitorDoc, RunMock, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{OfMonitor, config, needs::of_run};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::run::{StartRun, data_rows, preview},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum CheckKind {
    /// Nothing left to run.
    Gone,
    /// The chosen environment is gone.
    Environment,
    /// The data file cannot be read, or the dataset gives no row.
    Data,
    /// The answering mock is gone, or lacks the chosen scenario.
    Mock,
    /// A question at send time has no default.
    Question,
    /// The vault lacks an item used.
    VaultMissing,
    /// The vault is locked and the monitor keeps no copy.
    VaultLocked,
    /// An item from an external store cannot be fetched unattended.
    Keystore,
    /// A script uses the vault without being always allowed.
    Script,
    /// Someone must sign in through the browser.
    Login,
    /// A variable has no value.
    Variable,
    /// The environment is marked as real.
    Careful,
    /// The proxy only exists in the terminal's environment variables.
    Proxy,
}

#[derive(Clone, Debug, Serialize, TS)]
pub(super) struct CheckProblem {
    pub kind: CheckKind,
    pub text: String,
    /// Names of the things mentioned in `text`.
    pub names: Vec<String>,
    /// ID of the item to open for fixing. Gone things have none.
    pub item: Option<String>,
    /// The scheduled run would send nothing.
    pub blocks: bool,
}

pub(super) fn blocker(kind: CheckKind, text: impl Into<String>) -> CheckProblem {
    CheckProblem {
        kind,
        text: text.into(),
        names: vec![],
        item: None,
        blocks: true,
    }
}

pub(super) fn note(kind: CheckKind, text: impl Into<String>, names: Vec<String>) -> CheckProblem {
    CheckProblem {
        kind,
        text: text.into(),
        names,
        item: None,
        blocks: false,
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct CheckMonitor {
    /// A saved monitor.
    id: Option<String>,
    /// Or one being edited, not saved.
    doc: Option<MonitorDoc>,
}

pub(super) async fn check(ctx: Ctx, params: CheckMonitor) -> Result<Vec<CheckProblem>, ApiError> {
    let id = params.id.unwrap_or_default();
    let doc = match params.doc {
        Some(doc) => doc,
        None => {
            let id = id.clone();
            let entry = ctx.files(move |files| files.monitor(&id).cloned()).await?;
            // A broken file is already reported in `problem`; its empty content adds nothing.
            if entry.problem.is_some() {
                return Ok(vec![]);
            }
            (*entry.doc).clone()
        }
    };
    let of = OfMonitor::new(&id, ctx.app.settings(), &doc.send, false);
    let ctx = Ctx {
        monitor: Some(of.into()),
        ..ctx
    };
    problems(&ctx, &id, &doc).await
}

/// `ctx` must carry the monitor's way of sending.
pub(super) async fn problems(
    ctx: &Ctx,
    monitor: &str,
    doc: &MonitorDoc,
) -> Result<Vec<CheckProblem>, ApiError> {
    let (targets, run) = (doc.targets.clone(), doc.run.clone());
    let (mut found, has_requests, is_here, dataset) = ctx
        .files(move |files| {
            let (mut found, has_requests) = in_files(files, &targets, run.environment.as_deref());
            found.extend(run.mocks.iter().filter_map(|one| mock_problem(files, one)));
            let dataset = run.rows.map(|rows| rows.dataset);
            let dataset = dataset.filter(|id| files.get(id).is_ok());
            let is_here = targets.iter().any(|id| files.get(id).is_ok());
            Ok((found, has_requests, is_here, dataset))
        })
        .await?;
    if !has_requests {
        // WebSocket and gRPC items are in collections but cannot run in a collection run.
        let why = match is_here {
            true => "there is no HTTP request to run in the selection",
            false => "a collection, folder or request this monitor runs no longer exists",
        };
        found.insert(0, blocker(CheckKind::Gone, why));
    }
    if let Some(problem) = data_problem(ctx, doc).await? {
        found.push(problem);
    }
    if found.iter().any(|one| one.blocks) {
        return Ok(found);
    }
    let config = config::config_of(ctx, doc, None).await?;
    let planned = match preview(ctx, StartRun::of_monitor(doc.targets.clone(), config)).await {
        Ok(planned) => planned,
        Err(error) => {
            // Requests remain and nothing above applies, so asking the dataset shows it is the one
            // not answering.
            let kind = match doc.run.rows {
                Some(_) => CheckKind::Data,
                None => CheckKind::Gone,
            };
            found.push(CheckProblem {
                item: dataset,
                ..blocker(kind, error.message)
            });
            return Ok(found);
        }
    };
    let monitor = monitor.to_owned();
    let key = ctx.app.vault_key_unused().await?;
    let mut rest = ctx
        .blocking(move |ctx| of_run(ctx, &monitor, &planned, key.as_ref()))
        .await?;
    found.append(&mut rest);
    Ok(found)
}

/// With `true` when at least one request is left to run.
fn in_files(
    files: &Workspace,
    targets: &[String],
    environment: Option<&str>,
) -> (Vec<CheckProblem>, bool) {
    let mut found = vec![];
    match environment
        .filter(|id| !id.is_empty())
        .map(|id| files.get(id))
    {
        Some(Err(_)) => found.push(blocker(
            CheckKind::Environment,
            "the environment chosen for the run no longer exists",
        )),
        Some(Ok(entry)) => {
            if let Doc::Environment(environment) = entry.doc.as_ref()
                && environment.careful
            {
                let name = environment.name.clone();
                let text = format!(
                    "\"{name}\" is marked as a real environment, and a monitor would send requests there on its own"
                );
                found.push(note(CheckKind::Careful, text, vec![name]));
            }
        }
        None => {}
    }
    (found, !config::requests_of(files, targets).is_empty())
}

fn mock_problem(files: &Workspace, wanted: &RunMock) -> Option<CheckProblem> {
    let mock = files.get(&wanted.mock).ok();
    let Some((Doc::Mock(doc), entry)) = mock.map(|entry| (entry.doc.as_ref(), entry)) else {
        let why = "the mock answering instead of the real server no longer exists";
        return Some(blocker(CheckKind::Mock, why));
    };
    let scenario = wanted.scenario.trim();
    let text = if let Some(problem) = &entry.problem {
        problem.message.clone()
    } else if wanted.url.trim().is_empty() {
        format!(
            "the base address mock \"{}\" answers for is not set",
            doc.name
        )
    } else if !scenario.is_empty() && doc.scenarios.iter().all(|one| one.name != scenario) {
        format!("mock \"{}\" has no scenario \"{scenario}\"", doc.name)
    } else {
        return None;
    };
    Some(CheckProblem {
        names: vec![doc.name.clone()],
        item: Some(entry.id.clone()),
        ..blocker(CheckKind::Mock, text)
    })
}

async fn data_problem(ctx: &Ctx, doc: &MonitorDoc) -> Result<Option<CheckProblem>, ApiError> {
    let path = doc.run.data.trim().to_owned();
    if path.is_empty() {
        return Ok(None);
    }
    let root = ctx.space()?.root.clone();
    let read = tokio::task::spawn_blocking(move || data_rows(&root, &path));
    Ok(read
        .await?
        .err()
        .map(|error| blocker(CheckKind::Data, error.message)))
}
